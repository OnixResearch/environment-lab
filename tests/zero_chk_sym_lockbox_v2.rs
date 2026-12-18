use environment_lab::json::{to_pretty_string, JsonValue, ParseLimits};
use environment_lab::sha256::sha256_hex;
use environment_lab::zero_chk_sym_lockbox::{
    eval_v2_cryo_pump_regulator, eval_v2_freight_yard_scheduler, eval_v2_hydro_reservoir_dispatch,
    eval_v2_mesh_beacon_allocator, generate_zero_chk_sym_lockbox, grade_zero_chk_sym_submission,
    parse_zero_chk_sym_sealed_contracts, parse_zero_chk_sym_submission,
    verify_zero_chk_sym_public_zero_leak, ALL_FAMILIES, ALL_FAMILIES_V2, COHORT_COUNT,
    EPISODES_PER_COHORT, TOTAL_EPISODES, ZERO_CHK_SYM_LOCKBOX_ID, ZERO_CHK_SYM_LOCKBOX_ID_V2,
    ZERO_CHK_SYM_SUBMISSION_SCHEMA,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "envlab-zchk-sym-v2-test-{tag}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn make_v2_four_arm_submission_bytes(
    sealed: &BTreeMap<String, environment_lab::zero_chk_sym_lockbox::SealedZeroChkSymContract>,
    inject_false_consensus: bool,
) -> Vec<u8> {
    let mut raw_resps = Vec::new();
    let mut same_dual_resps = Vec::new();
    let mut qwen_single_resps = Vec::new();
    let mut xmodel_resps = Vec::new();

    for (idx, (tid, c)) in sealed.iter().enumerate() {
        let mk = |ans: Option<i64>, abstained: bool, cons: bool, rep: usize, calls: usize| {
            let mut m = BTreeMap::new();
            m.insert("task_id".into(), JsonValue::String(tid.clone()));
            m.insert(
                "answer".into(),
                ans.map(JsonValue::Int).unwrap_or(JsonValue::Null),
            );
            m.insert("abstained".into(), JsonValue::Bool(abstained));
            m.insert("consensus_reached".into(), JsonValue::Bool(cons));
            m.insert("claimed_pass".into(), JsonValue::Bool(false));
            m.insert("repair_rounds".into(), JsonValue::Uint(rep as u64));
            m.insert("wall_ms".into(), JsonValue::Float(120.0));
            m.insert("llm_calls".into(), JsonValue::Uint(calls as u64));
            m.insert("llm_tokens".into(), JsonValue::Uint(420));
            JsonValue::Object(m)
        };

        // Arm 1: Raw Inkling (0/32)
        raw_resps.push(mk(Some(c.expected_answer + 17), false, false, 0, 1));

        // Arm 2: Same-model dual (28/32 with 4 false consensus on hydro reservoir)
        let same_ok = idx % 8 != 1;
        same_dual_resps.push(mk(
            Some(if same_ok {
                c.expected_answer
            } else {
                c.expected_answer + 5
            }),
            false,
            true,
            0,
            2,
        ));

        // Arm 3: Standalone Qwen3-8B Python-AST (26/32)
        let qwen_ok = idx % 5 != 0;
        qwen_single_resps.push(mk(
            Some(if qwen_ok {
                c.expected_answer
            } else {
                c.expected_answer + 3
            }),
            false,
            false,
            0,
            1,
        ));

        // Arm 4: Cross-model consensus (30/32 passed, 2 abstained, 0 false consensus unless injected)
        if inject_false_consensus && idx == 0 {
            xmodel_resps.push(mk(Some(c.expected_answer + 99), false, true, 0, 2));
        } else if idx % 16 == 15 {
            xmodel_resps.push(mk(None, true, false, 1, 4));
        } else {
            xmodel_resps.push(mk(
                Some(c.expected_answer),
                false,
                true,
                usize::from(idx % 8 == 1),
                2,
            ));
        }
    }

    let make_arm = |arm_id: &str, resps: Vec<JsonValue>, dis: u64, rep_dis: u64, rep_flt: u64| {
        let mut am = BTreeMap::new();
        am.insert("arm_id".into(), JsonValue::String(arm_id.into()));
        am.insert(
            "state_sha256".into(),
            JsonValue::String(sha256_hex(arm_id.as_bytes())),
        );
        am.insert("compile_errors".into(), JsonValue::Uint(0));
        am.insert("runtime_errors".into(), JsonValue::Uint(0));
        am.insert(
            "differential_disagreements_caught".into(),
            JsonValue::Uint(dis),
        );
        am.insert(
            "repaired_from_disagreement".into(),
            JsonValue::Uint(rep_dis),
        );
        am.insert("repaired_from_fault".into(), JsonValue::Uint(rep_flt));
        am.insert("responses".into(), JsonValue::Array(resps));
        JsonValue::Object(am)
    };

    let mut root = BTreeMap::new();
    root.insert(
        "schema_version".into(),
        JsonValue::String(ZERO_CHK_SYM_SUBMISSION_SCHEMA.into()),
    );
    root.insert(
        "lockbox_id".into(),
        JsonValue::String(ZERO_CHK_SYM_LOCKBOX_ID_V2.into()),
    );
    root.insert(
        "attempt_id".into(),
        JsonValue::String("wave-x6-test-attempt".into()),
    );
    root.insert(
        "candidate_arm_id".into(),
        JsonValue::String("arm_x6_cross_model_consensus".into()),
    );
    root.insert(
        "candidate_sha256".into(),
        JsonValue::String(sha256_hex(b"cand-x6")),
    );
    root.insert(
        "root_arm_id".into(),
        JsonValue::String("arm_x6_raw_inkling_480".into()),
    );
    root.insert(
        "root_sha256".into(),
        JsonValue::String(sha256_hex(b"root-x6")),
    );
    root.insert(
        "model_name".into(),
        JsonValue::String("Inkling-2-Mini-UD-Q4_K_M + Qwen3-8B".into()),
    );
    root.insert(
        "model_sha256".into(),
        JsonValue::String(sha256_hex(b"cross-model")),
    );
    root.insert(
        "engine_name".into(),
        JsonValue::String("llama.cpp + swarm-cuda".into()),
    );
    root.insert(
        "device_name".into(),
        JsonValue::String("NVIDIA GB10".into()),
    );
    root.insert("max_new_tokens".into(), JsonValue::Uint(480));
    root.insert(
        "arms".into(),
        JsonValue::Array(vec![
            make_arm("arm_x6_raw_inkling_480", raw_resps, 0, 0, 0),
            make_arm("arm_x6_same_model_dual", same_dual_resps, 0, 0, 0),
            make_arm("arm_x6_qwen3_single_py", qwen_single_resps, 0, 0, 0),
            make_arm("arm_x6_cross_model_consensus", xmodel_resps, 6, 4, 1),
        ]),
    );
    to_pretty_string(&JsonValue::Object(root)).into_bytes()
}

#[test]
fn v2_lockbox_is_zero_check_balanced_and_100pct_disjoint_from_v1() {
    let v1 = generate_zero_chk_sym_lockbox(ZERO_CHK_SYM_LOCKBOX_ID).expect("generate v1");
    let v2 = generate_zero_chk_sym_lockbox(ZERO_CHK_SYM_LOCKBOX_ID_V2).expect("generate v2");

    assert_eq!(v2.manifest.lockbox_id, ZERO_CHK_SYM_LOCKBOX_ID_V2);
    assert_eq!(v2.manifest.cohort_count, COHORT_COUNT);
    assert_eq!(v2.manifest.episodes_per_cohort, EPISODES_PER_COHORT);
    assert_eq!(v2.manifest.total_episodes, TOTAL_EPISODES);
    assert_eq!(v2.manifest.public_checks_per_prompt, 0);
    assert_ne!(v1.manifest.seed, v2.manifest.seed);

    // 100% disjoint family names
    let f1: BTreeSet<&str> = ALL_FAMILIES.into_iter().collect();
    let f2: BTreeSet<&str> = ALL_FAMILIES_V2.into_iter().collect();
    assert!(
        f1.is_disjoint(&f2),
        "v1 and v2 family names must be disjoint"
    );

    // Verify v2 zero-leak and zero-check
    let pub_v2_str = to_pretty_string(&v2.public_tasks_json);
    verify_zero_chk_sym_public_zero_leak(
        pub_v2_str.as_bytes(),
        Some(&v2.manifest),
        ParseLimits::default(),
    )
    .expect("v2 public tasks must pass zero-leak & zero-check");

    // Verify 100% disjoint task_ids and prompts from v1
    let v1_tasks = v1
        .public_tasks_json
        .req_field("tasks")
        .unwrap()
        .as_array()
        .unwrap();
    let v2_tasks = v2
        .public_tasks_json
        .req_field("tasks")
        .unwrap()
        .as_array()
        .unwrap();
    let v1_ids: BTreeSet<&str> = v1_tasks
        .iter()
        .map(|t| t.req_field("task_id").unwrap().as_str().unwrap())
        .collect();
    let v1_prompts: BTreeSet<&str> = v1_tasks
        .iter()
        .map(|t| t.req_field("prompt").unwrap().as_str().unwrap())
        .collect();
    for t in v2_tasks {
        let tid = t.req_field("task_id").unwrap().as_str().unwrap();
        let prompt = t.req_field("prompt").unwrap().as_str().unwrap();
        assert!(
            !v1_ids.contains(tid),
            "v2 task_id `{tid}` overlapped with v1"
        );
        assert!(!v1_prompts.contains(prompt), "v2 prompt overlapped with v1");
    }

    // Verify balanced families & distinct positive answers
    let sealed_str = to_pretty_string(&v2.sealed_contracts_json);
    let sealed = parse_zero_chk_sym_sealed_contracts(sealed_str.as_bytes(), ParseLimits::default())
        .expect("parse v2 sealed");
    assert_eq!(sealed.len(), TOTAL_EPISODES);

    let mut fam_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut cohort_fam_counts: BTreeMap<(usize, String), usize> = BTreeMap::new();
    let mut distinct_answers = BTreeSet::new();
    for c in sealed.values() {
        assert!(
            c.expected_answer > 0,
            "v2 task `{}` ({}) produced non-positive answer {}",
            c.task_id,
            c.family,
            c.expected_answer
        );
        distinct_answers.insert(c.expected_answer);
        *fam_counts.entry(c.family.clone()).or_default() += 1;
        *cohort_fam_counts
            .entry((c.cohort_index, c.family.clone()))
            .or_default() += 1;
    }
    assert!(
        distinct_answers.len() >= 28,
        "expected >= 28 distinct answers across 32 v2 tasks, got {}",
        distinct_answers.len()
    );
    for fam in ALL_FAMILIES_V2 {
        assert_eq!(fam_counts.get(fam).copied().unwrap_or(0), 8);
        for ci in 0..COHORT_COUNT {
            assert_eq!(
                cohort_fam_counts
                    .get(&(ci, fam.to_string()))
                    .copied()
                    .unwrap_or(0),
                2
            );
        }
    }

    // Smoke checks on all 4 v2 evaluators
    assert!(eval_v2_cryo_pump_regulator(280, 160, 10, 340, 110, 70, 42, 820) > 0);
    assert!(eval_v2_hydro_reservoir_dispatch(220, 190, 9, 110, 330, 160, 18, 45, 620) > 0);
    assert!(eval_v2_freight_yard_scheduler(130, 210, 10, 360, 65, 85, 390, 11, 80) > 0);
    assert!(eval_v2_mesh_beacon_allocator(150, 230, 10, 90, 100, 60, 5, 440) > 0);
}

#[test]
fn v2_grader_tracks_x6_metrics_all_3_baselines_and_refuses_second_replay_rc1() {
    let bin = env!("CARGO_BIN_EXE_environment-lab");
    let root = temp_dir("cli-v2");
    let pop_dir = root.join("pop");
    let sealed_dir = root.join("sealed");
    let export_dir = root.join("exported");
    let grade1_dir = root.join("grade1");
    let grade2_dir = root.join("grade2");

    // 1. Seal v2 (writes ledger to sealed_dir/lockbox_ledger.json)
    let st_seal = Command::new(bin)
        .args([
            "seal-zero-chk-sym-lockbox",
            "--lockbox-id",
            ZERO_CHK_SYM_LOCKBOX_ID_V2,
            "--population-dir",
            pop_dir.to_str().unwrap(),
            "--sealed-dir",
            sealed_dir.to_str().unwrap(),
        ])
        .output()
        .expect("seal v2");
    assert!(
        st_seal.status.success(),
        "seal v2 failed: {}",
        String::from_utf8_lossy(&st_seal.stderr)
    );
    let ledger_path = sealed_dir.join("lockbox_ledger.json");
    assert!(
        ledger_path.is_file(),
        "v2 ledger must live under sealed_dir"
    );

    // 2. Export v2 public tasks
    let st_exp = Command::new(bin)
        .args([
            "export-zero-chk-sym-tasks",
            "--population-dir",
            pop_dir.to_str().unwrap(),
            "--out",
            export_dir.to_str().unwrap(),
        ])
        .output()
        .expect("export v2");
    assert!(st_exp.status.success());
    assert!(export_dir.join("COMPLETE").is_file());

    // 3. Grade clean 4-arm submission -> ADVANCE_BLIND_LOCKBOX
    let sealed_bytes = fs::read(sealed_dir.join("sealed_contracts.json")).expect("read sealed");
    let sealed = parse_zero_chk_sym_sealed_contracts(&sealed_bytes, ParseLimits::default())
        .expect("parse sealed");
    let sub_path = root.join("submission.json");
    fs::write(&sub_path, make_v2_four_arm_submission_bytes(&sealed, false)).expect("write sub");

    let st_g1 = Command::new(bin)
        .args([
            "grade-zero-chk-sym-submission",
            "--submission",
            sub_path.to_str().unwrap(),
            "--lockbox-ledger",
            ledger_path.to_str().unwrap(),
            "--population-dir",
            pop_dir.to_str().unwrap(),
            "--sealed-dir",
            sealed_dir.to_str().unwrap(),
            "--timestamp",
            "2026-11-28T21:00:00Z",
            "--out",
            grade1_dir.to_str().unwrap(),
        ])
        .output()
        .expect("grade1 v2");
    assert!(
        st_g1.status.success(),
        "grade1 failed: {}",
        String::from_utf8_lossy(&st_g1.stderr)
    );
    assert!(grade1_dir.join("COMPLETE").is_file());
    let verdict_bytes = fs::read(grade1_dir.join("aggregate_verdict.json")).expect("read verdict");
    let verdict =
        environment_lab::json::parse_bounded_bytes(&verdict_bytes, ParseLimits::default())
            .expect("parse verdict");
    assert_eq!(
        verdict.req_field("decision").unwrap().as_str(),
        Some("ADVANCE_BLIND_LOCKBOX")
    );

    let cand = verdict
        .req_field("arms")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a.req_field("arm_id").unwrap().as_str() == Some("arm_x6_cross_model_consensus"))
        .expect("candidate arm present");
    assert_eq!(
        cand.req_field("false_consensus_count").unwrap().as_u64(),
        Some(0)
    );
    assert_eq!(
        cand.req_field("disagreements_caught").unwrap().as_u64(),
        Some(6)
    );
    assert_eq!(
        cand.req_field("repairs_succeeded").unwrap().as_u64(),
        Some(5)
    );
    assert_eq!(
        cand.req_field("consensus_precision").unwrap().as_f64(),
        Some(1.0)
    );
    assert_eq!(
        cand.req_field("per_family")
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        4
    );

    // Must compare candidate vs all 3 baselines
    let cmps = verdict
        .req_field("paired_comparisons")
        .unwrap()
        .as_array()
        .unwrap();
    for baseline in [
        "arm_x6_raw_inkling_480",
        "arm_x6_same_model_dual",
        "arm_x6_qwen3_single_py",
    ] {
        let want = format!("arm_x6_cross_model_consensus vs {baseline}");
        assert!(
            cmps.iter()
                .any(|c| c.req_field("comparison").unwrap().as_str() == Some(want.as_str())),
            "missing paired comparison `{want}`"
        );
    }

    // 4. 2nd replay MUST fail with rc = 1
    let st_g2 = Command::new(bin)
        .args([
            "grade-zero-chk-sym-submission",
            "--submission",
            sub_path.to_str().unwrap(),
            "--lockbox-ledger",
            ledger_path.to_str().unwrap(),
            "--population-dir",
            pop_dir.to_str().unwrap(),
            "--sealed-dir",
            sealed_dir.to_str().unwrap(),
            "--timestamp",
            "2026-11-28T21:01:00Z",
            "--out",
            grade2_dir.to_str().unwrap(),
        ])
        .output()
        .expect("grade2 v2");
    assert_eq!(st_g2.status.code(), Some(1));
    assert!(!grade2_dir.exists());

    // 5. Verify in-memory false consensus blocks ADVANCE
    let gen = generate_zero_chk_sym_lockbox(ZERO_CHK_SYM_LOCKBOX_ID_V2).unwrap();
    let bad_bytes = make_v2_four_arm_submission_bytes(&sealed, true);
    let bad_sha = sha256_hex(&bad_bytes);
    let bad_sub = parse_zero_chk_sym_submission(&bad_bytes, ParseLimits::default()).unwrap();
    let bad_res = grade_zero_chk_sym_submission(
        &gen.manifest,
        &sealed,
        &bad_sub,
        &bad_sha,
        &gen.initial_ledger,
        "2026-11-28T21:02:00Z",
    )
    .unwrap();
    assert_eq!(
        bad_res
            .aggregate_verdict_json
            .req_field("decision")
            .unwrap()
            .as_str(),
        Some("NO_ADVANCE")
    );

    let _ = fs::remove_dir_all(&root);
}

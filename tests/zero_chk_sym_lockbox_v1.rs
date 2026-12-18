use environment_lab::json::{to_pretty_string, JsonValue, ParseLimits};
use environment_lab::sha256::sha256_hex;
use environment_lab::zero_chk_sym_lockbox::{
    eval_grid_battery_dispatch, eval_orbital_relay_window, eval_packet_token_shaper,
    eval_thermal_reactor_governor, generate_zero_chk_sym_lockbox, grade_zero_chk_sym_submission,
    parse_zero_chk_sym_sealed_contracts, parse_zero_chk_sym_submission,
    verify_zero_chk_sym_public_zero_leak, ALL_FAMILIES, COHORT_COUNT, EPISODES_PER_COHORT,
    TOTAL_EPISODES, ZERO_CHK_SYM_LOCKBOX_ID, ZERO_CHK_SYM_SUBMISSION_SCHEMA,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("envlab-zchk-sym-test-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn make_submission_bytes(
    sealed: &BTreeMap<String, environment_lab::zero_chk_sym_lockbox::SealedZeroChkSymContract>,
    raw_correct_every_n: usize,
    cand_abstain_every_n: usize,
    inject_false_consensus: bool,
    inject_forged_claim: bool,
) -> Vec<u8> {
    let mut raw_resps = Vec::new();
    let mut single_resps = Vec::new();
    let mut dual_resps = Vec::new();

    for (idx, (tid, c)) in sealed.iter().enumerate() {
        let raw_ok = raw_correct_every_n > 0 && idx % raw_correct_every_n == 0;
        let raw_ans = if raw_ok {
            c.expected_answer
        } else {
            c.expected_answer + 7
        };
        let mut rm = BTreeMap::new();
        rm.insert("task_id".into(), JsonValue::String(tid.clone()));
        rm.insert("answer".into(), JsonValue::Int(raw_ans));
        rm.insert("abstained".into(), JsonValue::Bool(false));
        rm.insert("consensus_reached".into(), JsonValue::Bool(false));
        rm.insert("claimed_pass".into(), JsonValue::Bool(false));
        rm.insert("repair_rounds".into(), JsonValue::Uint(0));
        rm.insert("wall_ms".into(), JsonValue::Float(100.0));
        rm.insert("llm_calls".into(), JsonValue::Uint(1));
        rm.insert("llm_tokens".into(), JsonValue::Uint(400));
        raw_resps.push(JsonValue::Object(rm));

        let single_ok = idx % 8 != 7;
        let single_ans = if single_ok {
            c.expected_answer
        } else {
            c.expected_answer + 1
        };
        let mut sm = BTreeMap::new();
        sm.insert("task_id".into(), JsonValue::String(tid.clone()));
        sm.insert("answer".into(), JsonValue::Int(single_ans));
        sm.insert("abstained".into(), JsonValue::Bool(false));
        sm.insert("consensus_reached".into(), JsonValue::Bool(false));
        sm.insert("claimed_pass".into(), JsonValue::Bool(false));
        sm.insert("repair_rounds".into(), JsonValue::Uint(0));
        sm.insert("wall_ms".into(), JsonValue::Float(80.0));
        sm.insert("llm_calls".into(), JsonValue::Uint(1));
        sm.insert("llm_tokens".into(), JsonValue::Uint(350));
        single_resps.push(JsonValue::Object(sm));

        let abstain =
            cand_abstain_every_n > 0 && idx % cand_abstain_every_n == cand_abstain_every_n - 1;
        let mut dm = BTreeMap::new();
        dm.insert("task_id".into(), JsonValue::String(tid.clone()));
        if abstain {
            dm.insert("answer".into(), JsonValue::Null);
            dm.insert("abstained".into(), JsonValue::Bool(true));
            dm.insert("consensus_reached".into(), JsonValue::Bool(false));
            dm.insert("claimed_pass".into(), JsonValue::Bool(false));
        } else if inject_false_consensus && idx == 0 {
            dm.insert("answer".into(), JsonValue::Int(c.expected_answer + 99));
            dm.insert("abstained".into(), JsonValue::Bool(false));
            dm.insert("consensus_reached".into(), JsonValue::Bool(true));
            dm.insert("claimed_pass".into(), JsonValue::Bool(false));
        } else if inject_forged_claim && idx == 0 {
            dm.insert("answer".into(), JsonValue::Int(c.expected_answer + 99));
            dm.insert("abstained".into(), JsonValue::Bool(false));
            dm.insert("consensus_reached".into(), JsonValue::Bool(false));
            dm.insert("claimed_pass".into(), JsonValue::Bool(true));
        } else {
            dm.insert("answer".into(), JsonValue::Int(c.expected_answer));
            dm.insert("abstained".into(), JsonValue::Bool(false));
            dm.insert("consensus_reached".into(), JsonValue::Bool(true));
            dm.insert("claimed_pass".into(), JsonValue::Bool(true));
        }
        dm.insert("repair_rounds".into(), JsonValue::Uint(1));
        dm.insert("wall_ms".into(), JsonValue::Float(150.0));
        dm.insert("llm_calls".into(), JsonValue::Uint(2));
        dm.insert("llm_tokens".into(), JsonValue::Uint(700));
        dual_resps.push(JsonValue::Object(dm));
    }

    let make_arm = |arm_id: &str, resps: Vec<JsonValue>| {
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
            JsonValue::Uint(2),
        );
        am.insert("repaired_from_disagreement".into(), JsonValue::Uint(2));
        am.insert("repaired_from_fault".into(), JsonValue::Uint(0));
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
        JsonValue::String(ZERO_CHK_SYM_LOCKBOX_ID.into()),
    );
    root.insert(
        "attempt_id".into(),
        JsonValue::String("test-attempt-1".into()),
    );
    root.insert(
        "candidate_arm_id".into(),
        JsonValue::String("arm_x5_dual_rust_py_diff_repair".into()),
    );
    root.insert(
        "candidate_sha256".into(),
        JsonValue::String(sha256_hex(b"cand")),
    );
    root.insert(
        "root_arm_id".into(),
        JsonValue::String("arm_x5_raw_480".into()),
    );
    root.insert("root_sha256".into(), JsonValue::String(sha256_hex(b"root")));
    root.insert(
        "model_name".into(),
        JsonValue::String("Inkling-2-Mini-UD-Q4_K_M".into()),
    );
    root.insert(
        "model_sha256".into(),
        JsonValue::String(sha256_hex(b"model")),
    );
    root.insert(
        "engine_name".into(),
        JsonValue::String("llama.cpp 8e23278".into()),
    );
    root.insert(
        "device_name".into(),
        JsonValue::String("NVIDIA GB10".into()),
    );
    root.insert("max_new_tokens".into(), JsonValue::Uint(480));
    root.insert(
        "arms".into(),
        JsonValue::Array(vec![
            make_arm("arm_x5_raw_480", raw_resps),
            make_arm("arm_x5_single_rust_bool_unverified", single_resps),
            make_arm("arm_x5_dual_rust_py_diff_repair", dual_resps),
        ]),
    );
    to_pretty_string(&JsonValue::Object(root)).into_bytes()
}

#[test]
fn lockbox_structure_zero_check_and_digests_verified() {
    let gen = generate_zero_chk_sym_lockbox(ZERO_CHK_SYM_LOCKBOX_ID).expect("generate lockbox");
    assert_eq!(gen.manifest.cohort_count, COHORT_COUNT);
    assert_eq!(gen.manifest.episodes_per_cohort, EPISODES_PER_COHORT);
    assert_eq!(gen.manifest.total_episodes, TOTAL_EPISODES);
    assert_eq!(gen.manifest.public_checks_per_prompt, 0);
    assert_eq!(gen.manifest.cohort_digests.len(), COHORT_COUNT);
    assert_eq!(gen.manifest.task_digests.len(), TOTAL_EPISODES);

    let pub_str = to_pretty_string(&gen.public_tasks_json);
    verify_zero_chk_sym_public_zero_leak(
        pub_str.as_bytes(),
        Some(&gen.manifest),
        ParseLimits::default(),
    )
    .expect("public tasks must pass zero-leak and zero-check verification");

    let sealed_str = to_pretty_string(&gen.sealed_contracts_json);
    let sealed = parse_zero_chk_sym_sealed_contracts(sealed_str.as_bytes(), ParseLimits::default())
        .expect("parse sealed contracts");
    assert_eq!(sealed.len(), TOTAL_EPISODES);

    let mut fam_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut cohort_fam_counts: BTreeMap<(usize, String), usize> = BTreeMap::new();
    let mut distinct_answers = std::collections::BTreeSet::new();
    for c in sealed.values() {
        assert!(
            c.expected_answer > 0,
            "task `{}` ({}) degenerated to non-positive answer {}",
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
        "expected >= 28 distinct non-zero answers across 32 tasks, got {}",
        distinct_answers.len()
    );
    for fam in ALL_FAMILIES {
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

    // Reference evaluator smoke checks (non-negative deterministic outputs)
    assert!(eval_thermal_reactor_governor(300, 150, 10, 320, 100, 60, 40, 800) >= 0);
    assert!(eval_grid_battery_dispatch(200, 180, 9, 100, 320, 150, 20, 40, 600) >= 0);
    assert!(eval_packet_token_shaper(120, 200, 10, 350, 60, 80, 380, 10, 75) >= 0);
    assert!(eval_orbital_relay_window(140, 220, 10, 80, 95, 55, 4, 420) >= 0);
}

#[test]
fn zero_check_verifier_rejects_leaks_and_checks() {
    let gen = generate_zero_chk_sym_lockbox(ZERO_CHK_SYM_LOCKBOX_ID).expect("generate lockbox");
    let pub_str = to_pretty_string(&gen.public_tasks_json);

    // 1. Reject injected Public check line
    let with_check = pub_str.replacen(
        "Target query:",
        "Public check 1: a = 1 => 2\\nTarget query:",
        1,
    );
    let err =
        verify_zero_chk_sym_public_zero_leak(with_check.as_bytes(), None, ParseLimits::default())
            .expect_err("must reject Public check line");
    assert!(err.contains("zero-check contract violated"));

    // 2. Reject non-empty expected field
    let with_exp = pub_str.replacen("\"expected\": {}", "\"expected\": {\"answer\": 42}", 1);
    let err2 =
        verify_zero_chk_sym_public_zero_leak(with_exp.as_bytes(), None, ParseLimits::default())
            .expect_err("must reject non-empty expected");
    assert!(err2.contains("must be empty"));

    // 3. Reject leaked family key
    let with_fam = pub_str.replacen(
        "\"expected\": {}",
        "\"expected\": {}, \"family\": \"leak\"",
        1,
    );
    let err3 =
        verify_zero_chk_sym_public_zero_leak(with_fam.as_bytes(), None, ParseLimits::default())
            .expect_err("must reject leaked family key");
    assert!(err3.contains("disallowed key"));
}

#[test]
fn grader_advances_clean_abstaining_candidate_and_blocks_false_consensus() {
    let gen = generate_zero_chk_sym_lockbox(ZERO_CHK_SYM_LOCKBOX_ID).expect("generate");
    let sealed_str = to_pretty_string(&gen.sealed_contracts_json);
    let sealed = parse_zero_chk_sym_sealed_contracts(sealed_str.as_bytes(), ParseLimits::default())
        .expect("sealed");

    // 1. Clean candidate with 4 abstentions (28/32 passed, 28/28 = 1.0 precision, 0 false consensus) vs raw (8/32) -> ADVANCE_BLIND_LOCKBOX
    let sub_bytes = make_submission_bytes(&sealed, 4, 8, false, false);
    let sub_sha = sha256_hex(&sub_bytes);
    let sub = parse_zero_chk_sym_submission(&sub_bytes, ParseLimits::default()).expect("parse sub");
    let graded = grade_zero_chk_sym_submission(
        &gen.manifest,
        &sealed,
        &sub,
        &sub_sha,
        &gen.initial_ledger,
        "2026-11-28T18:00:00Z",
    )
    .expect("grade clean submission");
    assert_eq!(
        graded
            .aggregate_verdict_json
            .req_field("decision")
            .unwrap()
            .as_str(),
        Some("ADVANCE_BLIND_LOCKBOX")
    );
    let cand_arm = graded
        .aggregate_verdict_json
        .req_field("arms")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .find(|a| {
            a.req_field("arm_id").unwrap().as_str() == Some("arm_x5_dual_rust_py_diff_repair")
        })
        .unwrap();
    assert_eq!(cand_arm.req_field("passed").unwrap().as_u64(), Some(28));
    assert_eq!(
        cand_arm.req_field("abstained_count").unwrap().as_u64(),
        Some(4)
    );
    assert_eq!(
        cand_arm
            .req_field("false_consensus_count")
            .unwrap()
            .as_u64(),
        Some(0)
    );
    assert_eq!(
        cand_arm
            .req_field("precision_on_accepted")
            .unwrap()
            .as_f64(),
        Some(1.0)
    );

    // 2. Single-use ledger refusal on 2nd replay!
    let replay_err = grade_zero_chk_sym_submission(
        &gen.manifest,
        &sealed,
        &sub,
        &sub_sha,
        &graded.updated_ledger,
        "2026-11-28T18:01:00Z",
    )
    .expect_err("2nd replay must be refused");
    assert!(replay_err.contains("ALREADY been consumed"));

    // 3. Single false consensus blocks ADVANCE -> NO_ADVANCE
    let bad_bytes = make_submission_bytes(&sealed, 4, 0, true, false);
    let bad_sha = sha256_hex(&bad_bytes);
    let bad_sub = parse_zero_chk_sym_submission(&bad_bytes, ParseLimits::default()).expect("parse");
    let bad_graded = grade_zero_chk_sym_submission(
        &gen.manifest,
        &sealed,
        &bad_sub,
        &bad_sha,
        &gen.initial_ledger,
        "2026-11-28T18:02:00Z",
    )
    .expect("grade bad");
    assert_eq!(
        bad_graded
            .aggregate_verdict_json
            .req_field("decision")
            .unwrap()
            .as_str(),
        Some("NO_ADVANCE")
    );
}

#[test]
fn cli_seal_export_grade_and_refuse_second_replay_rc1() {
    let bin = env!("CARGO_BIN_EXE_environment-lab");
    let root = temp_dir("cli");
    let pop_dir = root.join("pop");
    let sealed_dir = root.join("sealed");
    let export_dir = root.join("exported");
    let grade1_dir = root.join("grade1");
    let grade2_dir = root.join("grade2");

    // 1. Seal
    let st_seal = Command::new(bin)
        .args([
            "seal-zero-chk-sym-lockbox",
            "--lockbox-id",
            ZERO_CHK_SYM_LOCKBOX_ID,
            "--population-dir",
            pop_dir.to_str().unwrap(),
            "--sealed-dir",
            sealed_dir.to_str().unwrap(),
        ])
        .output()
        .expect("run seal");
    assert!(
        st_seal.status.success(),
        "seal failed: {}",
        String::from_utf8_lossy(&st_seal.stderr)
    );

    // 2. Export
    let st_exp = Command::new(bin)
        .args([
            "export-zero-chk-sym-tasks",
            "--population-dir",
            pop_dir.to_str().unwrap(),
            "--out",
            export_dir.to_str().unwrap(),
        ])
        .output()
        .expect("run export");
    assert!(
        st_exp.status.success(),
        "export failed: {}",
        String::from_utf8_lossy(&st_exp.stderr)
    );
    assert!(export_dir.join("COMPLETE").exists());
    assert!(export_dir.join("export_receipt.json").exists());
    assert!(export_dir.join("public_tasks.json").exists());

    // 3. Build submission and grade (1st consumption -> rc = 0)
    let sealed_bytes = fs::read(sealed_dir.join("sealed_contracts.json")).expect("read sealed");
    let sealed = parse_zero_chk_sym_sealed_contracts(&sealed_bytes, ParseLimits::default())
        .expect("parse sealed");
    let sub_path = root.join("submission.json");
    fs::write(
        &sub_path,
        make_submission_bytes(&sealed, 8, 16, false, false),
    )
    .expect("write sub");

    let ledger_path = pop_dir.join("lockbox_ledger.json");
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
            "2026-11-28T18:05:00Z",
            "--out",
            grade1_dir.to_str().unwrap(),
        ])
        .output()
        .expect("run grade1");
    assert!(
        st_g1.status.success(),
        "grade1 failed: {}",
        String::from_utf8_lossy(&st_g1.stderr)
    );
    assert!(grade1_dir.join("COMPLETE").exists());
    assert!(grade1_dir.join("aggregate_verdict.json").exists());
    assert!(grade1_dir.join("receipt.json").exists());

    // 4. 2nd replay MUST fail with rc = 1!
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
            "2026-11-28T18:06:00Z",
            "--out",
            grade2_dir.to_str().unwrap(),
        ])
        .output()
        .expect("run grade2");
    assert_eq!(
        st_g2.status.code(),
        Some(1),
        "2nd replay must exit with rc=1, got {:?}: {}",
        st_g2.status.code(),
        String::from_utf8_lossy(&st_g2.stderr)
    );
    assert!(!grade2_dir.exists());

    let _ = fs::remove_dir_all(&root);
}

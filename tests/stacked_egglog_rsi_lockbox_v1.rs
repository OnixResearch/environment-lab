use environment_lab::json::{parse_bounded_bytes, to_pretty_string, JsonValue, ParseLimits};
use environment_lab::prompt_lint::lint_lockbox_pack;
use environment_lab::stacked_egglog_rsi_lockbox::{
    generate_stacked_egglog_rsi_lockbox, grade_stacked_egglog_rsi_submission,
    parse_stacked_egglog_rsi_sealed_contracts, parse_stacked_egglog_rsi_submission,
    verify_stacked_egglog_rsi_public_zero_leak, ARM_GEN0_FROZEN_24L, ARM_GEN1_EGGLOG_M3_E1,
    ARM_GEN2_1FORM_ABLATION, ARM_GEN2_QUAD_HYBRID_QWEN3, ARM_GEN2_STACKED_EGGLOG_M3_E2,
    BANNED_PRIOR_FAMILIES, REQUIRED_ARM_IDS, STACKED_EGGLOG_RSI_LOCKBOX_ID,
    STACKED_EGGLOG_RSI_SUBMISSION_SCHEMA, TIER_1, TIER_2, TOTAL_EPISODES, TOTAL_HIDDEN_TESTS,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn unique_temp_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "envlab_stacked_egglog_rsi_{tag}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn lockbox_v1_generation_zero_leak_prompt_lint_and_vm_oracle() {
    let gen = generate_stacked_egglog_rsi_lockbox(STACKED_EGGLOG_RSI_LOCKBOX_ID)
        .expect("generate lockbox");
    assert_eq!(gen.manifest.total_episodes, TOTAL_EPISODES);
    assert_eq!(gen.manifest.total_hidden_tests, TOTAL_HIDDEN_TESTS);
    assert_eq!(gen.manifest.tier1_episodes, 24);
    assert_eq!(gen.manifest.tier2_episodes, 24);
    assert!(gen.manifest.prompt_lint_passed);

    let pub_str = to_pretty_string(&gen.public_tasks_json);
    verify_stacked_egglog_rsi_public_zero_leak(
        pub_str.as_bytes(),
        Some(&gen.manifest),
        ParseLimits::default(),
    )
    .expect("zero leak public tasks");

    let lint = lint_lockbox_pack(pub_str.as_bytes(), ParseLimits::default()).expect("prompt lint");
    assert!(lint.passed, "expected 0 prompt_lint findings");
    assert_eq!(lint.clean_tasks, TOTAL_EPISODES);

    let sealed_str = to_pretty_string(&gen.sealed_contracts_json);
    let contracts =
        parse_stacked_egglog_rsi_sealed_contracts(sealed_str.as_bytes(), ParseLimits::default())
            .expect("parse sealed");
    assert_eq!(contracts.len(), TOTAL_EPISODES);

    let banned: BTreeSet<&str> = BANNED_PRIOR_FAMILIES.iter().copied().collect();
    let mut t1 = 0usize;
    let mut t2 = 0usize;
    for c in &contracts {
        assert!(!banned.contains(c.family.as_str()));
        assert_eq!(c.hidden_vm_tests.len(), 5);
        if c.tier == TIER_1 {
            t1 += 1;
        } else if c.tier == TIER_2 {
            t2 += 1;
        } else {
            panic!("unexpected tier {}", c.tier);
        }
    }
    assert_eq!(t1, 24);
    assert_eq!(t2, 24);
}

#[test]
fn lockbox_v1_cli_grade_monotone_multi_gen_and_refuse_second_replay_rc1() {
    let tmp = unique_temp_dir("cli_replay");
    let pop_dir = tmp.join("pop");
    let sealed_dir = tmp.join("sealed");
    let export_dir = tmp.join("exported");
    let grade1_dir = tmp.join("grade1");
    let grade2_dir = tmp.join("grade2");
    let bin = env!("CARGO_BIN_EXE_environment-lab");

    // 1. Seal
    let st = Command::new(bin)
        .args([
            "seal-stacked-egglog-rsi-lockbox",
            "--lockbox-id",
            STACKED_EGGLOG_RSI_LOCKBOX_ID,
            "--population-dir",
            pop_dir.to_str().unwrap(),
            "--sealed-dir",
            sealed_dir.to_str().unwrap(),
        ])
        .output()
        .expect("seal");
    assert!(
        st.status.success(),
        "seal failed: {}",
        String::from_utf8_lossy(&st.stderr)
    );

    // 2. Prompt lint CLI
    let lint_out = Command::new(bin)
        .args(["lint-prompts", "--population", pop_dir.to_str().unwrap()])
        .output()
        .expect("lint-prompts");
    assert!(
        lint_out.status.success(),
        "lint-prompts failed: {}",
        String::from_utf8_lossy(&lint_out.stderr)
    );

    // 3. Export stripped public tasks
    let exp = Command::new(bin)
        .args([
            "export-stacked-egglog-rsi-tasks",
            "--population-dir",
            pop_dir.to_str().unwrap(),
            "--out",
            export_dir.to_str().unwrap(),
        ])
        .output()
        .expect("export");
    assert!(
        exp.status.success(),
        "export failed: {}",
        String::from_utf8_lossy(&exp.stderr)
    );
    assert!(export_dir.join("COMPLETE").is_file());

    // 4. Construct synthetic 5-arm submission with monotone Gen-0 (12/48) < Gen-1 (28/48) < Gen-2 (44/48)
    let sealed_bytes = fs::read(sealed_dir.join("sealed_contracts.json")).unwrap();
    let contracts =
        parse_stacked_egglog_rsi_sealed_contracts(&sealed_bytes, ParseLimits::default()).unwrap();

    let mut arms_json = Vec::new();
    for arm_id in REQUIRED_ARM_IDS {
        let mut resps = Vec::new();
        for c in &contracts {
            let pass = match arm_id {
                ARM_GEN0_FROZEN_24L => c.tier == TIER_1 && c.episode_index % 2 == 0,
                ARM_GEN1_EGGLOG_M3_E1 => c.tier == TIER_1 || c.episode_index < 2,
                ARM_GEN2_STACKED_EGGLOG_M3_E2 => true,
                ARM_GEN2_1FORM_ABLATION => c.tier == TIER_1,
                ARM_GEN2_QUAD_HYBRID_QWEN3 => true,
                _ => false,
            };
            let dsl = if pass {
                c.reference_dsl.clone()
            } else {
                format!(
                    "fn solve({}) {{\n    return 0\n}}",
                    c.param_names.join(", ")
                )
            };
            let mut rm = BTreeMap::new();
            rm.insert("task_id".into(), JsonValue::String(c.task_id.clone()));
            rm.insert("dsl_source".into(), JsonValue::String(dsl));
            rm.insert(
                "answer".into(),
                if pass {
                    JsonValue::Int(c.expected_answer)
                } else {
                    JsonValue::Int(0)
                },
            );
            rm.insert("claimed_pass".into(), JsonValue::Bool(pass));
            rm.insert("wall_ms".into(), JsonValue::Float(120.0));
            rm.insert("llm_calls".into(), JsonValue::Uint(1));
            rm.insert(
                "qwen3_escalated".into(),
                JsonValue::Bool(arm_id == ARM_GEN2_QUAD_HYBRID_QWEN3 && !pass),
            );
            rm.insert("egglog_raw_bc_instrs".into(), JsonValue::Uint(20));
            rm.insert("egglog_opt_bc_instrs".into(), JsonValue::Uint(16));
            resps.push(JsonValue::Object(rm));
        }
        let mut am = BTreeMap::new();
        am.insert("arm_id".into(), JsonValue::String(arm_id.into()));
        am.insert("state_sha256".into(), JsonValue::String("0".repeat(64)));
        am.insert("optimizer_updates".into(), JsonValue::Uint(6));
        am.insert("teacher_calls".into(), JsonValue::Uint(0));
        am.insert("retention_pass".into(), JsonValue::Uint(12));
        am.insert("retention_total".into(), JsonValue::Uint(12));
        am.insert("responses".into(), JsonValue::Array(resps));
        arms_json.push(JsonValue::Object(am));
    }

    let mut sub_obj = BTreeMap::new();
    sub_obj.insert(
        "schema_version".into(),
        JsonValue::String(STACKED_EGGLOG_RSI_SUBMISSION_SCHEMA.into()),
    );
    sub_obj.insert(
        "lockbox_id".into(),
        JsonValue::String(STACKED_EGGLOG_RSI_LOCKBOX_ID.into()),
    );
    sub_obj.insert(
        "attempt_id".into(),
        JsonValue::String("unit-test-attempt".into()),
    );
    sub_obj.insert(
        "model_label".into(),
        JsonValue::String("RWKV7-G1j-1.5B".into()),
    );
    sub_obj.insert("qwen3_label".into(), JsonValue::String("Qwen3-8B".into()));
    sub_obj.insert("device_name".into(), JsonValue::String("CPU-TEST".into()));
    sub_obj.insert(
        "candidate_arm_id".into(),
        JsonValue::String(ARM_GEN2_STACKED_EGGLOG_M3_E2.into()),
    );
    sub_obj.insert("candidate_sha256".into(), JsonValue::String("1".repeat(64)));
    sub_obj.insert(
        "root_arm_id".into(),
        JsonValue::String(ARM_GEN0_FROZEN_24L.into()),
    );
    sub_obj.insert("root_sha256".into(), JsonValue::String("2".repeat(64)));
    sub_obj.insert("arms".into(), JsonValue::Array(arms_json));

    let sub_path = tmp.join("submission.json");
    let sub_str = to_pretty_string(&JsonValue::Object(sub_obj));
    fs::write(&sub_path, sub_str.as_bytes()).unwrap();
    let _ = parse_stacked_egglog_rsi_submission(sub_str.as_bytes(), ParseLimits::default())
        .expect("parse submission");

    let ledger_path = pop_dir.join("lockbox_ledger.json");

    // 5. Grade ONCE -> succeeds & outputs ADVANCE_STACKED_MULTI_GEN
    let g1 = Command::new(bin)
        .args([
            "grade-stacked-egglog-rsi-submission",
            "--submission",
            sub_path.to_str().unwrap(),
            "--lockbox-ledger",
            ledger_path.to_str().unwrap(),
            "--population-dir",
            pop_dir.to_str().unwrap(),
            "--sealed-dir",
            sealed_dir.to_str().unwrap(),
            "--timestamp",
            "2026-11-29T03:00:00Z",
            "--out",
            grade1_dir.to_str().unwrap(),
        ])
        .output()
        .expect("grade 1");
    assert!(
        g1.status.success(),
        "grade 1 failed: {}",
        String::from_utf8_lossy(&g1.stderr)
    );
    assert!(grade1_dir.join("COMPLETE").is_file());
    let verdict_bytes = fs::read(grade1_dir.join("aggregate_verdict.json")).unwrap();
    let verdict_val = parse_bounded_bytes(&verdict_bytes, ParseLimits::default()).unwrap();
    assert_eq!(
        verdict_val.req_field("decision").unwrap().as_str().unwrap(),
        "ADVANCE_STACKED_MULTI_GEN"
    );
    assert_eq!(
        verdict_val
            .req_field("monotone_gen0_lt_gen1_lt_gen2")
            .unwrap()
            .as_bool(),
        Some(true)
    );

    // 6. Grade SECOND TIME -> MUST FAIL with rc = 1!
    let g2 = Command::new(bin)
        .args([
            "grade-stacked-egglog-rsi-submission",
            "--submission",
            sub_path.to_str().unwrap(),
            "--lockbox-ledger",
            ledger_path.to_str().unwrap(),
            "--population-dir",
            pop_dir.to_str().unwrap(),
            "--sealed-dir",
            sealed_dir.to_str().unwrap(),
            "--timestamp",
            "2026-11-29T03:01:00Z",
            "--out",
            grade2_dir.to_str().unwrap(),
        ])
        .output()
        .expect("grade 2");
    assert_eq!(
        g2.status.code(),
        Some(1),
        "2nd replay MUST exit rc = 1, got {:?}",
        g2.status.code()
    );
    assert!(!grade2_dir.exists());

    // Direct unit check on forged-claim detection
    let gen = generate_stacked_egglog_rsi_lockbox(STACKED_EGGLOG_RSI_LOCKBOX_ID).unwrap();
    let mut sub_parsed =
        parse_stacked_egglog_rsi_submission(sub_str.as_bytes(), ParseLimits::default()).unwrap();
    sub_parsed.arms[0].responses[0].dsl_source = "fn solve() { return 0 }".into();
    sub_parsed.arms[0].responses[0].claimed_pass = true;
    let graded = grade_stacked_egglog_rsi_submission(
        &gen.manifest,
        &contracts,
        &sub_parsed,
        &"f".repeat(64),
        &gen.initial_ledger,
        "2026-11-29T03:02:00Z",
    )
    .unwrap();
    assert_eq!(
        graded
            .aggregate_verdict_json
            .req_field("total_forged_claims_all_arms")
            .unwrap()
            .as_u64(),
        Some(1)
    );

    let _ = fs::remove_dir_all(&tmp);
}

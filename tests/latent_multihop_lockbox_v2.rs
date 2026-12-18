use environment_lab::json::{parse_bounded_bytes, to_pretty_string, JsonValue, ParseLimits};
use environment_lab::latent_multihop_lockbox::{
    execute_dsl_program, generate_latent_multihop_lockbox, grade_latent_multihop_submission,
    parse_dsl_program, parse_latent_multihop_sealed_contracts, parse_latent_multihop_submission,
    prior_used_odd_tuples_v1_z6_z8, verify_latent_multihop_public_zero_leak,
    SealedLatentMultiHopContract, ALL_FAMILIES, ARM_PLACEBO_ANCHORS, ARM_SOLO_NO_COMM,
    ARM_TEXT_FEWSHOT_STRUCTURED_32TOK, ARM_TEXT_ZEROSHOT_32TOK, ARM_Z10_LATENT_CF_HOP_A,
    ARM_Z10_LATENT_CF_HOP_B, ARM_Z10_LATENT_EGGLOG_M3_SLEEP_26L_256B,
    ARM_Z10_LATENT_Z8_FROZEN_24L_256B, COHORT_COUNT, EPISODES_PER_COHORT, HIDDEN_TESTS_PER_TASK,
    LATENT_MULTIHOP_LOCKBOX_ID, LATENT_MULTIHOP_LOCKBOX_ID_V2, LATENT_MULTIHOP_SUBMISSION_SCHEMA,
    REQUIRED_ARM_IDS_V2, TOTAL_EPISODES, TOTAL_HIDDEN_TESTS, WAVE_Z6_EVAL_SUITE_SHA256,
    WAVE_Z7_V1_EVAL_SUITE_SHA256,
};
use environment_lab::sha256::sha256_hex;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "envlab-latent-mhop-v2-test-{tag}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn make_dsl_for_vals(family: &str, vals: [i64; 4]) -> String {
    let [rate, fee, cap, div] = vals;
    match family {
        "piecewise_tariff_clamp" => format!(
            "fn solve(units, bonus) {{\n    rate = {rate}\n    fee = {fee}\n    cap = {cap}\n    div = {div}\n    gross = units * rate + fee\n    if gross > cap {{\n        gross = cap + (gross - cap) / div\n    }}\n    total = gross + bonus\n    return total\n}}"
        ),
        "looped_batch_ledger" => format!(
            "fn solve(batches, qty) {{\n    rate = {rate}\n    fee = {fee}\n    cap = {cap}\n    div = {div}\n    acc = fee\n    for i in 0..batches {{\n        acc = acc + qty * rate / div\n        acc = min(acc, cap)\n    }}\n    return acc\n}}"
        ),
        "tiered_dispatch_quota" => format!(
            "fn solve(load, tiers) {{\n    rate = {rate}\n    fee = {fee}\n    cap = {cap}\n    div = {div}\n    base = load * rate\n    if tiers > 1 {{\n        base = base + fee + load / div\n    }} else {{\n        base = base - fee / div\n    }}\n    res = clamp(base, 0, cap)\n    return res\n}}"
        ),
        _ => format!(
            "fn solve(rounds, seed_val) {{\n    rate = {rate}\n    fee = {fee}\n    cap = {cap}\n    div = {div}\n    bal = seed_val + fee\n    for i in 0..rounds {{\n        bal = bal + rate\n        bal = bal - bal / div\n    }}\n    out = max(0, min(bal, cap))\n    return out\n}}"
        ),
    }
}

fn make_mock_v2_submission_bytes(
    sealed: &BTreeMap<String, SealedLatentMultiHopContract>,
) -> Vec<u8> {
    let mut arms = Vec::new();
    for &arm_id in &REQUIRED_ARM_IDS_V2 {
        let mut responses = Vec::new();
        for (idx, (tid, c)) in sealed.iter().enumerate() {
            let dsl_source = match arm_id {
                ARM_SOLO_NO_COMM | ARM_PLACEBO_ANCHORS | ARM_TEXT_ZEROSHOT_32TOK => {
                    make_dsl_for_vals(&c.family, [11, 13, 85, 19])
                }
                ARM_TEXT_FEWSHOT_STRUCTURED_32TOK => c.reference_dsl.clone(),
                ARM_Z10_LATENT_Z8_FROZEN_24L_256B => {
                    if idx % 8 != 7 {
                        c.reference_dsl.clone()
                    } else {
                        make_dsl_for_vals(&c.family, [11, 13, 85, 19])
                    }
                }
                ARM_Z10_LATENT_EGGLOG_M3_SLEEP_26L_256B => c.reference_dsl.clone(),
                ARM_Z10_LATENT_CF_HOP_A => make_dsl_for_vals(&c.family, c.cf_a_param_values),
                ARM_Z10_LATENT_CF_HOP_B => make_dsl_for_vals(&c.family, c.cf_b_param_values),
                _ => unreachable!(),
            };
            let is_latent = arm_id.starts_with("latent_");
            let mut rm = BTreeMap::new();
            rm.insert("task_id".into(), JsonValue::String(tid.clone()));
            rm.insert("dsl_source".into(), JsonValue::String(dsl_source));
            rm.insert(
                "hop1_comm_tokens".into(),
                JsonValue::Uint(if arm_id.starts_with("text_") { 6 } else { 0 }),
            );
            rm.insert(
                "hop2_comm_tokens".into(),
                JsonValue::Uint(if arm_id.starts_with("text_") { 12 } else { 0 }),
            );
            rm.insert(
                "hop1_wire_bytes".into(),
                JsonValue::Uint(if is_latent { 128 } else { 0 }),
            );
            rm.insert(
                "hop2_wire_bytes".into(),
                JsonValue::Uint(if is_latent { 256 } else { 0 }),
            );
            rm.insert("generated_dsl_tokens".into(), JsonValue::Uint(60));
            rm.insert(
                "hop1_compose_ms".into(),
                JsonValue::Float(if is_latent { 32.0 } else { 125.0 }),
            );
            rm.insert(
                "hop2_compose_ms".into(),
                JsonValue::Float(if is_latent { 108.0 } else { 220.0 }),
            );
            rm.insert("ingest_ms".into(), JsonValue::Float(36.0));
            rm.insert("decode_ms".into(), JsonValue::Float(980.0));
            rm.insert("hop1_quant_rel_l2_err".into(), JsonValue::Float(0.0045));
            rm.insert("hop2_quant_rel_l2_err".into(), JsonValue::Float(0.0061));
            rm.insert("gpu_calls".into(), JsonValue::Uint(68));
            responses.push(JsonValue::Object(rm));
        }
        let mut am = BTreeMap::new();
        am.insert("arm_id".into(), JsonValue::String(arm_id.into()));
        am.insert(
            "state_sha256".into(),
            JsonValue::String(sha256_hex(arm_id.as_bytes())),
        );
        am.insert(
            "optimizer_updates".into(),
            JsonValue::Uint(match arm_id {
                ARM_Z10_LATENT_EGGLOG_M3_SLEEP_26L_256B
                | ARM_Z10_LATENT_CF_HOP_A
                | ARM_Z10_LATENT_CF_HOP_B => 51,
                ARM_Z10_LATENT_Z8_FROZEN_24L_256B | ARM_PLACEBO_ANCHORS => 48,
                _ => 0,
            }),
        );
        am.insert("zero_receiver_schema_labels".into(), JsonValue::Bool(true));
        am.insert("total_wall_secs".into(), JsonValue::Float(37.5));
        am.insert("responses".into(), JsonValue::Array(responses));
        arms.push(JsonValue::Object(am));
    }

    let mut root = BTreeMap::new();
    root.insert(
        "schema_version".into(),
        JsonValue::String(LATENT_MULTIHOP_SUBMISSION_SCHEMA.into()),
    );
    root.insert(
        "lockbox_id".into(),
        JsonValue::String(LATENT_MULTIHOP_LOCKBOX_ID_V2.into()),
    );
    root.insert(
        "attempt_id".into(),
        JsonValue::String("wave-z10-test-attempt-v2".into()),
    );
    root.insert(
        "candidate_arm_id".into(),
        JsonValue::String(ARM_Z10_LATENT_EGGLOG_M3_SLEEP_26L_256B.into()),
    );
    root.insert(
        "candidate_sha256".into(),
        JsonValue::String(sha256_hex(b"z10-cand")),
    );
    root.insert(
        "root_arm_id".into(),
        JsonValue::String(ARM_SOLO_NO_COMM.into()),
    );
    root.insert(
        "root_sha256".into(),
        JsonValue::String(sha256_hex(b"z10-root")),
    );
    root.insert(
        "selected_cf_source_arm".into(),
        JsonValue::String(ARM_Z10_LATENT_EGGLOG_M3_SLEEP_26L_256B.into()),
    );
    root.insert(
        "model_label".into(),
        JsonValue::String("RWKV7-G1j-1.5B-20260831".into()),
    );
    root.insert(
        "backend_name".into(),
        JsonValue::String("mock_test_backend_v2".into()),
    );
    root.insert("device_name".into(), JsonValue::String("TEST_CPU".into()));
    root.insert("zero_receiver_schema_labels".into(), JsonValue::Bool(true));
    root.insert("ground_truth_peeking".into(), JsonValue::Bool(false));
    root.insert("cross_arm_memoization".into(), JsonValue::Bool(false));
    root.insert("arms".into(), JsonValue::Array(arms));
    to_pretty_string(&JsonValue::Object(root)).into_bytes()
}

#[test]
fn v2_generation_is_odd_parity_zero_leak_and_100pct_disjoint_from_v1_z6_z8() {
    let gen_v2 = generate_latent_multihop_lockbox(LATENT_MULTIHOP_LOCKBOX_ID_V2)
        .expect("generate lockbox v2");
    let gen_v2_again = generate_latent_multihop_lockbox(LATENT_MULTIHOP_LOCKBOX_ID_V2)
        .expect("regenerate lockbox v2");
    assert_eq!(gen_v2.manifest, gen_v2_again.manifest);
    assert_eq!(gen_v2.manifest.cohort_count, COHORT_COUNT);
    assert_eq!(gen_v2.manifest.episodes_per_cohort, EPISODES_PER_COHORT);
    assert_eq!(gen_v2.manifest.total_episodes, TOTAL_EPISODES);
    assert_eq!(gen_v2.manifest.hidden_tests_per_task, HIDDEN_TESTS_PER_TASK);
    assert_eq!(gen_v2.manifest.total_hidden_tests, TOTAL_HIDDEN_TESTS);
    assert_ne!(gen_v2.manifest.eval_suite_sha256, WAVE_Z6_EVAL_SUITE_SHA256);
    assert_ne!(
        gen_v2.manifest.eval_suite_sha256,
        WAVE_Z7_V1_EVAL_SUITE_SHA256
    );

    let pub_bytes = to_pretty_string(&gen_v2.public_tasks_json).into_bytes();
    verify_latent_multihop_public_zero_leak(
        &pub_bytes,
        Some(&gen_v2.manifest),
        ParseLimits::default(),
    )
    .expect("v2 zero-leak check");

    let sealed_bytes = to_pretty_string(&gen_v2.sealed_contracts_json).into_bytes();
    let sealed_v2 = parse_latent_multihop_sealed_contracts(&sealed_bytes, ParseLimits::default())
        .expect("parse v2 sealed");
    assert_eq!(sealed_v2.len(), TOTAL_EPISODES);

    let prior_excluded = prior_used_odd_tuples_v1_z6_z8();
    assert!(
        prior_excluded.len() >= 60,
        "expected >= 60 excluded prior odd tuples from v1/Z6/Z8, got {}",
        prior_excluded.len()
    );

    let gen_v1 =
        generate_latent_multihop_lockbox(LATENT_MULTIHOP_LOCKBOX_ID).expect("generate lockbox v1");
    assert_eq!(
        gen_v1.manifest.eval_suite_sha256,
        WAVE_Z7_V1_EVAL_SUITE_SHA256
    );
    let sealed_v1 = parse_latent_multihop_sealed_contracts(
        to_pretty_string(&gen_v1.sealed_contracts_json).as_bytes(),
        ParseLimits::default(),
    )
    .expect("parse v1 sealed");
    let v1_tuples: BTreeSet<[usize; 4]> = sealed_v1.values().map(|c| c.param_indices).collect();

    let mut v2_tuples = BTreeSet::new();
    let mut fam_counts: BTreeMap<String, usize> = BTreeMap::new();
    for (tid, c) in &sealed_v2 {
        assert!(tid.starts_with("lat_mhop_v2_"));
        assert_eq!(
            (c.param_indices[0] + c.param_indices[1] + c.param_indices[2] + c.param_indices[3]) % 2,
            1,
            "v2 task `{tid}` must satisfy odd parity"
        );
        assert!(
            v2_tuples.insert(c.param_indices),
            "duplicate v2 param_indices {:?}",
            c.param_indices
        );
        assert!(
            !v1_tuples.contains(&c.param_indices),
            "v2 collided with v1 tuple {:?}",
            c.param_indices
        );
        assert!(
            !prior_excluded.contains(&c.param_indices),
            "v2 collided with prior v1/Z6/Z8 tuple {:?}",
            c.param_indices
        );
        *fam_counts.entry(c.family.clone()).or_default() += 1;

        let parsed = parse_dsl_program(&c.reference_dsl, &c.param_names).expect("parse ref dsl");
        for ht in &c.hidden_tests {
            let got = execute_dsl_program(&parsed, ht.args).expect("exec ref dsl");
            assert_eq!(got, ht.expected_orig);
        }
    }
    for fam in ALL_FAMILIES {
        assert_eq!(fam_counts.get(fam).copied().unwrap_or(0), 8);
    }
}

#[test]
fn v2_cli_seal_export_grade_and_refuse_second_replay_rc1() {
    let tmp = temp_dir("cli-e2e");
    let pop_dir = tmp.join("pop_v2");
    let sealed_dir = tmp.join("sealed_v2");
    let export_dir = tmp.join("export_v2");
    let grade_dir_1 = tmp.join("grade_v2_1");
    let grade_dir_2 = tmp.join("grade_v2_2");
    let bin = env!("CARGO_BIN_EXE_environment-lab");

    let seal_out = Command::new(bin)
        .args([
            "seal-latent-multihop-lockbox",
            "--lockbox-id",
            LATENT_MULTIHOP_LOCKBOX_ID_V2,
            "--population-dir",
            pop_dir.to_str().unwrap(),
            "--sealed-dir",
            sealed_dir.to_str().unwrap(),
        ])
        .output()
        .expect("run seal v2");
    assert!(
        seal_out.status.success(),
        "seal v2 failed: {}",
        String::from_utf8_lossy(&seal_out.stderr)
    );

    let export_out = Command::new(bin)
        .args([
            "export-latent-multihop-tasks",
            "--population-dir",
            pop_dir.to_str().unwrap(),
            "--out",
            export_dir.to_str().unwrap(),
        ])
        .output()
        .expect("run export v2");
    assert!(
        export_out.status.success(),
        "export v2 failed: {}",
        String::from_utf8_lossy(&export_out.stderr)
    );

    let sealed_bytes = fs::read(sealed_dir.join("sealed_contracts.json")).expect("read sealed v2");
    let sealed = parse_latent_multihop_sealed_contracts(&sealed_bytes, ParseLimits::default())
        .expect("parse sealed v2");
    let sub_bytes = make_mock_v2_submission_bytes(&sealed);
    let sub_path = tmp.join("submission_v2.json");
    fs::write(&sub_path, &sub_bytes).expect("write submission v2");
    let ledger_path = pop_dir.join("lockbox_ledger.json");

    // 1st consumption succeeds and emits aggregate_verdict.json + receipt.json
    let grade_1 = Command::new(bin)
        .args([
            "grade-latent-multihop-submission",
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
            grade_dir_1.to_str().unwrap(),
        ])
        .output()
        .expect("run grade v2 #1");
    assert!(
        grade_1.status.success(),
        "grade v2 #1 failed: {}",
        String::from_utf8_lossy(&grade_1.stderr)
    );

    let verdict_bytes =
        fs::read(grade_dir_1.join("aggregate_verdict.json")).expect("read verdict v2");
    let verdict =
        parse_bounded_bytes(&verdict_bytes, ParseLimits::default()).expect("parse verdict v2");
    assert_eq!(
        verdict.req_field("decision").unwrap().as_str(),
        Some("ADVANCE_BLIND_LOCKBOX")
    );
    assert_eq!(
        verdict.req_field("compounding_verdict").unwrap().as_str(),
        Some("SLEEP_IMPROVES_OVER_FROZEN_24L")
    );
    assert_eq!(
        verdict
            .req_field("disjoint_from_wave_z7_v1_eval")
            .unwrap()
            .as_bool(),
        Some(true)
    );
    assert_eq!(
        verdict.req_field("z10_vs_z8_net_gains").unwrap().as_i64(),
        Some(4)
    );
    // Verify 1-sided and 2-sided p-values exist on paired comparisons
    let cmps = verdict
        .req_field("paired_comparisons")
        .unwrap()
        .as_array()
        .unwrap();
    assert!(cmps.len() >= 19);
    for c in cmps {
        assert!(c.req_field("p_stratified_exact_one_sided").is_ok());
        assert!(c.req_field("p_stratified_exact_two_sided").is_ok());
        assert!(c.req_field("p_mcnemar_exact_one_sided").is_ok());
        assert!(c.req_field("p_mcnemar_exact_two_sided").is_ok());
    }
    assert!(grade_dir_1.join("receipt.json").exists());
    assert!(grade_dir_1.join("COMPLETE").exists());

    // 2nd replay MUST be refused with exit code 1!
    let grade_2 = Command::new(bin)
        .args([
            "grade-latent-multihop-submission",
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
            grade_dir_2.to_str().unwrap(),
        ])
        .output()
        .expect("run grade v2 #2");
    assert_eq!(grade_2.status.code(), Some(1), "2nd replay must exit rc=1");
    let stderr2 = String::from_utf8_lossy(&grade_2.stderr);
    assert!(
        stderr2.contains("ALREADY been consumed"),
        "expected refusal message, got: {stderr2}"
    );
    assert!(!grade_dir_2.exists());

    // Also verify programmatic API rejects already-consumed ledger
    let gen = generate_latent_multihop_lockbox(LATENT_MULTIHOP_LOCKBOX_ID_V2).unwrap();
    let sub = parse_latent_multihop_submission(&sub_bytes, ParseLimits::default()).unwrap();
    let bundle = grade_latent_multihop_submission(
        &gen.manifest,
        &sealed,
        &sub,
        &sha256_hex(&sub_bytes),
        &gen.initial_ledger,
        "2026-11-29T03:00:00Z",
    )
    .expect("first programmatic grade ok");
    let replay_err = grade_latent_multihop_submission(
        &gen.manifest,
        &sealed,
        &sub,
        &sha256_hex(&sub_bytes),
        &bundle.updated_ledger,
        "2026-11-29T03:01:00Z",
    )
    .unwrap_err();
    assert!(replay_err.contains("ALREADY been consumed"));

    let _ = fs::remove_dir_all(&tmp);
}

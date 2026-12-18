use environment_lab::json::{parse_bounded_bytes, to_pretty_string, JsonValue, ParseLimits};
use environment_lab::latent_multihop_lockbox::{
    execute_dsl_program, generate_latent_multihop_lockbox, grade_latent_multihop_submission,
    parse_dsl_program, parse_latent_multihop_sealed_contracts, parse_latent_multihop_submission,
    verify_latent_multihop_public_zero_leak, SealedLatentMultiHopContract, ALL_FAMILIES,
    ARM_LATENT_RELAY_CF_HOP_A, ARM_LATENT_RELAY_CF_HOP_B, ARM_LATENT_RELAY_FP16_512B,
    ARM_LATENT_RELAY_INT8_256B, ARM_PLACEBO_ANCHORS, ARM_SOLO_NO_COMM,
    ARM_TEXT_FEWSHOT_STRUCTURED_32TOK, ARM_TEXT_ZEROSHOT_32TOK, COHORT_COUNT, EPISODES_PER_COHORT,
    HIDDEN_TESTS_PER_TASK, LATENT_MULTIHOP_LOCKBOX_ID, LATENT_MULTIHOP_SUBMISSION_SCHEMA,
    REQUIRED_ARM_IDS, TOTAL_EPISODES, TOTAL_HIDDEN_TESTS, WAVE_Z6_EVAL_SUITE_SHA256,
};
use environment_lab::sha256::sha256_hex;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "envlab-latent-mhop-test-{tag}-{}",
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

fn make_mock_submission_bytes(sealed: &BTreeMap<String, SealedLatentMultiHopContract>) -> Vec<u8> {
    let mut arms = Vec::new();
    for &arm_id in &REQUIRED_ARM_IDS {
        let mut responses = Vec::new();
        for (idx, (tid, c)) in sealed.iter().enumerate() {
            let dsl_source = match arm_id {
                ARM_SOLO_NO_COMM | ARM_PLACEBO_ANCHORS | ARM_TEXT_ZEROSHOT_32TOK => {
                    make_dsl_for_vals(&c.family, [11, 13, 85, 19])
                }
                ARM_TEXT_FEWSHOT_STRUCTURED_32TOK => {
                    if idx % 2 == 0 {
                        c.reference_dsl.clone()
                    } else {
                        make_dsl_for_vals(&c.family, [11, 13, 85, 19])
                    }
                }
                ARM_LATENT_RELAY_INT8_256B => {
                    if idx % 8 != 7 {
                        c.reference_dsl.clone()
                    } else {
                        make_dsl_for_vals(&c.family, [11, 13, 85, 19])
                    }
                }
                ARM_LATENT_RELAY_FP16_512B => c.reference_dsl.clone(),
                ARM_LATENT_RELAY_CF_HOP_A => make_dsl_for_vals(&c.family, c.cf_a_param_values),
                ARM_LATENT_RELAY_CF_HOP_B => make_dsl_for_vals(&c.family, c.cf_b_param_values),
                _ => unreachable!(),
            };
            let is_latent = arm_id.starts_with("latent_relay");
            let is_fp16 = arm_id == ARM_LATENT_RELAY_FP16_512B
                || arm_id == ARM_LATENT_RELAY_CF_HOP_A
                || arm_id == ARM_LATENT_RELAY_CF_HOP_B;
            let mut rm = BTreeMap::new();
            rm.insert("task_id".into(), JsonValue::String(tid.clone()));
            rm.insert("dsl_source".into(), JsonValue::String(dsl_source));
            rm.insert(
                "hop1_comm_tokens".into(),
                JsonValue::Uint(if arm_id.starts_with("text_") { 12 } else { 0 }),
            );
            rm.insert(
                "hop2_comm_tokens".into(),
                JsonValue::Uint(if arm_id.starts_with("text_") { 16 } else { 0 }),
            );
            rm.insert(
                "hop1_wire_bytes".into(),
                JsonValue::Uint(if is_latent { 128 } else { 0 }),
            );
            rm.insert(
                "hop2_wire_bytes".into(),
                JsonValue::Uint(if is_fp16 {
                    512
                } else if is_latent {
                    256
                } else {
                    0
                }),
            );
            rm.insert("generated_dsl_tokens".into(), JsonValue::Uint(62));
            rm.insert(
                "hop1_compose_ms".into(),
                JsonValue::Float(if is_latent { 32.0 } else { 150.0 }),
            );
            rm.insert(
                "hop2_compose_ms".into(),
                JsonValue::Float(if is_latent { 110.0 } else { 190.0 }),
            );
            rm.insert("ingest_ms".into(), JsonValue::Float(35.0));
            rm.insert("decode_ms".into(), JsonValue::Float(980.0));
            rm.insert("hop1_quant_rel_l2_err".into(), JsonValue::Float(0.005));
            rm.insert(
                "hop2_quant_rel_l2_err".into(),
                JsonValue::Float(if is_fp16 { 0.001 } else { 0.680 }),
            );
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
            JsonValue::Uint(
                if arm_id.starts_with("latent_") || arm_id == ARM_PLACEBO_ANCHORS {
                    80
                } else {
                    0
                },
            ),
        );
        am.insert("zero_receiver_schema_labels".into(), JsonValue::Bool(true));
        am.insert("total_wall_secs".into(), JsonValue::Float(36.0));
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
        JsonValue::String(LATENT_MULTIHOP_LOCKBOX_ID.into()),
    );
    root.insert(
        "attempt_id".into(),
        JsonValue::String("wave-z7-unit-test-1".into()),
    );
    root.insert(
        "candidate_arm_id".into(),
        JsonValue::String(ARM_LATENT_RELAY_FP16_512B.into()),
    );
    root.insert(
        "candidate_sha256".into(),
        JsonValue::String(sha256_hex(b"cand-fp16")),
    );
    root.insert(
        "root_arm_id".into(),
        JsonValue::String(ARM_SOLO_NO_COMM.into()),
    );
    root.insert(
        "root_sha256".into(),
        JsonValue::String(sha256_hex(b"root-solo")),
    );
    root.insert(
        "selected_cf_source_arm".into(),
        JsonValue::String(ARM_LATENT_RELAY_FP16_512B.into()),
    );
    root.insert(
        "model_label".into(),
        JsonValue::String("RWKV7-G1j-1.5B-20260831".into()),
    );
    root.insert(
        "backend_name".into(),
        JsonValue::String("rwkv7_g1j_1_5b_swarm_cuda_z7".into()),
    );
    root.insert(
        "device_name".into(),
        JsonValue::String("NVIDIA GB10".into()),
    );
    root.insert("zero_receiver_schema_labels".into(), JsonValue::Bool(true));
    root.insert("ground_truth_peeking".into(), JsonValue::Bool(false));
    root.insert("cross_arm_memoization".into(), JsonValue::Bool(false));
    root.insert("arms".into(), JsonValue::Array(arms));
    to_pretty_string(&JsonValue::Object(root)).into_bytes()
}

#[test]
fn lockbox_structure_odd_parity_disjointness_and_vm_verified() {
    let gen =
        generate_latent_multihop_lockbox(LATENT_MULTIHOP_LOCKBOX_ID).expect("generate lockbox");
    assert_eq!(gen.manifest.cohort_count, COHORT_COUNT);
    assert_eq!(gen.manifest.episodes_per_cohort, EPISODES_PER_COHORT);
    assert_eq!(gen.manifest.total_episodes, TOTAL_EPISODES);
    assert_eq!(gen.manifest.hidden_tests_per_task, HIDDEN_TESTS_PER_TASK);
    assert_eq!(gen.manifest.total_hidden_tests, TOTAL_HIDDEN_TESTS);
    assert_eq!(gen.manifest.tuple_parity, "odd_mod_2");
    assert_ne!(gen.manifest.eval_suite_sha256, WAVE_Z6_EVAL_SUITE_SHA256);

    let pub_str = to_pretty_string(&gen.public_tasks_json);
    verify_latent_multihop_public_zero_leak(
        pub_str.as_bytes(),
        Some(&gen.manifest),
        ParseLimits::default(),
    )
    .expect("public tasks must pass zero-leak check");

    let sealed_str = to_pretty_string(&gen.sealed_contracts_json);
    let sealed =
        parse_latent_multihop_sealed_contracts(sealed_str.as_bytes(), ParseLimits::default())
            .expect("parse sealed contracts");
    assert_eq!(sealed.len(), TOTAL_EPISODES);

    let mut seen_tuples = BTreeSet::new();
    let mut fam_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut cohort_fam_counts: BTreeMap<(usize, String), usize> = BTreeMap::new();

    for c in sealed.values() {
        // Strictly odd parity -> 0% overlap with Wave Z7 even-parity synthetic DEV split!
        let parity =
            (c.param_indices[0] + c.param_indices[1] + c.param_indices[2] + c.param_indices[3]) % 2;
        assert_eq!(parity, 1, "task `{}` must have odd parity", c.task_id);
        assert!(
            seen_tuples.insert(c.param_indices),
            "duplicate 4-tuple on `{}`",
            c.task_id
        );
        assert_eq!(c.hidden_tests.len(), HIDDEN_TESTS_PER_TASK);

        // Verify partner differs in all 4 coords
        let pa = sealed.get(&c.cf_partner_a_task_id).expect("cf partner A");
        for p in 0..4 {
            assert_ne!(c.param_indices[p], pa.param_indices[p]);
        }

        // Verify reference DSL passes all 5 hidden tests in independent VM
        let prog = parse_dsl_program(&c.reference_dsl, &c.param_names).expect("parse ref DSL");
        for ht in &c.hidden_tests {
            let got = execute_dsl_program(&prog, ht.args).expect("exec ref DSL");
            assert_eq!(got, ht.expected_orig);
        }

        *fam_counts.entry(c.family.clone()).or_default() += 1;
        *cohort_fam_counts
            .entry((c.cohort_index, c.family.clone()))
            .or_default() += 1;
    }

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
}

#[test]
fn zero_leak_verifier_rejects_tampering_and_sealed_keys() {
    let gen =
        generate_latent_multihop_lockbox(LATENT_MULTIHOP_LOCKBOX_ID).expect("generate lockbox");
    let pub_str = to_pretty_string(&gen.public_tasks_json);

    let with_exp = pub_str.replacen("\"expected\": {}", "\"expected\": {\"rate\": 3}", 1);
    let err1 =
        verify_latent_multihop_public_zero_leak(with_exp.as_bytes(), None, ParseLimits::default())
            .expect_err("must reject non-empty expected");
    assert!(err1.contains("must be empty"));

    let with_fam = pub_str.replacen(
        "\"expected\": {}",
        "\"expected\": {}, \"family\": \"piecewise_tariff_clamp\"",
        1,
    );
    let err2 =
        verify_latent_multihop_public_zero_leak(with_fam.as_bytes(), None, ParseLimits::default())
            .expect_err("must reject leaked family key");
    assert!(err2.contains("disallowed key"));

    let with_ht = pub_str.replacen(
        "\"expected\": {}",
        "\"expected\": {}, \"hidden_tests\": []",
        1,
    );
    let err3 =
        verify_latent_multihop_public_zero_leak(with_ht.as_bytes(), None, ParseLimits::default())
            .expect_err("must reject leaked hidden_tests key");
    assert!(err3.contains("disallowed key"));
}

#[test]
fn dsl_vm_safety_bounds_and_fail_closed() {
    let params = vec!["a".to_string(), "b".to_string()];

    // Division by zero fails closed
    let div0 = parse_dsl_program("fn solve(a, b) {\n return a / 0\n}", &params).expect("parse");
    assert!(execute_dsl_program(&div0, [10, 2]).is_err());

    // Excessive loop bound fails closed
    let big_loop = parse_dsl_program(
        "fn solve(a, b) {\n s = 0\n for i in 0..1000 {\n s = s + 1\n }\n return s\n}",
        &params,
    )
    .expect("parse");
    assert!(execute_dsl_program(&big_loop, [1, 2]).is_err());

    // Parameter mismatch fails closed
    assert!(parse_dsl_program("fn solve(x, y) {\n return x + y\n}", &params).is_err());
}

#[test]
fn cli_seal_export_grade_and_refuse_second_replay_rc1() {
    let bin = env!("CARGO_BIN_EXE_environment-lab");
    let root = temp_dir("cli-e2e");
    let pop_dir = root.join("pop");
    let sealed_dir = root.join("sealed");
    let export_dir = root.join("export");
    let grade1_dir = root.join("grade1");
    let grade2_dir = root.join("grade2");
    let sub_path = root.join("submission.json");

    let seal_out = Command::new(bin)
        .args([
            "seal-latent-multihop-lockbox",
            "--lockbox-id",
            LATENT_MULTIHOP_LOCKBOX_ID,
            "--population-dir",
            pop_dir.to_str().unwrap(),
            "--sealed-dir",
            sealed_dir.to_str().unwrap(),
        ])
        .output()
        .expect("run seal");
    assert!(
        seal_out.status.success(),
        "seal failed: {}",
        String::from_utf8_lossy(&seal_out.stderr)
    );

    let exp_out = Command::new(bin)
        .args([
            "export-latent-multihop-tasks",
            "--population-dir",
            pop_dir.to_str().unwrap(),
            "--out",
            export_dir.to_str().unwrap(),
        ])
        .output()
        .expect("run export");
    assert!(
        exp_out.status.success(),
        "export failed: {}",
        String::from_utf8_lossy(&exp_out.stderr)
    );
    assert!(export_dir.join("COMPLETE").is_file());
    assert!(export_dir.join("public_tasks.json").is_file());

    // Build synthetic submission (in unit test only; live runner never reads sealed_contracts!)
    let sealed_bytes = fs::read(sealed_dir.join("sealed_contracts.json")).expect("read sealed");
    let sealed = parse_latent_multihop_sealed_contracts(&sealed_bytes, ParseLimits::default())
        .expect("parse sealed");
    let sub_bytes = make_mock_submission_bytes(&sealed);
    fs::write(&sub_path, &sub_bytes).expect("write submission");

    // Verify in-process parser + grader works cleanly too
    let parsed_sub =
        parse_latent_multihop_submission(&sub_bytes, ParseLimits::default()).expect("parse sub");
    assert_eq!(parsed_sub.arms.len(), 8);

    // 1st grade succeeds & marks ledger consumed
    let ledger_path = pop_dir.join("lockbox_ledger.json");
    let grade1 = Command::new(bin)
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
            "2026-11-28T21:00:00Z",
            "--out",
            grade1_dir.to_str().unwrap(),
        ])
        .output()
        .expect("run grade1");
    assert!(
        grade1.status.success(),
        "grade1 failed: {}",
        String::from_utf8_lossy(&grade1.stderr)
    );
    assert!(grade1_dir.join("COMPLETE").is_file());
    assert!(grade1_dir.join("aggregate_verdict.json").is_file());
    assert!(grade1_dir.join("receipt.json").is_file());

    let verdict_bytes = fs::read(grade1_dir.join("aggregate_verdict.json")).expect("read verdict");
    let verdict =
        parse_bounded_bytes(&verdict_bytes, ParseLimits::default()).expect("parse verdict");
    assert_eq!(
        verdict.req_field("decision").unwrap().as_str(),
        Some("ADVANCE_BLIND_LOCKBOX")
    );
    assert_eq!(
        verdict.req_field("text_fewshot_verdict").unwrap().as_str(),
        Some("LATENT_BEATS_FEWSHOT_TEXT")
    );

    // 2nd replay MUST be strictly refused with exit code 1!
    let grade2 = Command::new(bin)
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
            "2026-11-28T21:01:00Z",
            "--out",
            grade2_dir.to_str().unwrap(),
        ])
        .output()
        .expect("run grade2");
    assert_eq!(
        grade2.status.code(),
        Some(1),
        "2nd replay must exit rc=1, got {:?}: {}",
        grade2.status.code(),
        String::from_utf8_lossy(&grade2.stderr)
    );
    assert!(
        String::from_utf8_lossy(&grade2.stderr).contains("ALREADY been consumed"),
        "stderr should report already consumed: {}",
        String::from_utf8_lossy(&grade2.stderr)
    );
    assert!(!grade2_dir.exists());

    // Also test in-process refusal on double consume
    let gen = generate_latent_multihop_lockbox(LATENT_MULTIHOP_LOCKBOX_ID).unwrap();
    let b1 = grade_latent_multihop_submission(
        &gen.manifest,
        &sealed,
        &parsed_sub,
        &sha256_hex(&sub_bytes),
        &gen.initial_ledger,
        "2026-11-28T21:00:00Z",
    )
    .expect("1st grade ok");
    let err = grade_latent_multihop_submission(
        &gen.manifest,
        &sealed,
        &parsed_sub,
        &sha256_hex(&sub_bytes),
        &b1.updated_ledger,
        "2026-11-28T21:01:00Z",
    )
    .expect_err("2nd replay must fail");
    assert!(err.contains("ALREADY been consumed"));

    let _ = fs::remove_dir_all(&root);
}

use environment_lab::json::{parse_bounded_bytes, to_pretty_string, ParseLimits};
use environment_lab::sha256::sha256_hex;
use environment_lab::tts_gen5_lockbox::{
    eval_adversarial_flat_reserve_floor, eval_adversarial_flat_royalty_cliff,
    eval_adversarial_freight_rebate_floor, eval_adversarial_linear_mod_once,
    eval_iterative_compound_reserve, eval_modular_step_scheduler, eval_progressive_royalty_tiers,
    eval_stepwise_freight_matrix, generate_tts_gen5_lockbox, grade_tts_gen5_submission,
    parse_tts_gen5_sealed_contracts, verify_tts_gen5_public_zero_leak, SubmittedTtsArm,
    SubmittedTtsResponse, TtsGen5Submission, ADVERSARIAL_EPISODES, COHORT_COUNT,
    EPISODES_PER_COHORT, FAMILY_ADV_FREIGHT, FAMILY_ADV_MODULAR, FAMILY_ADV_RESERVE,
    FAMILY_ADV_ROYALTY, FAMILY_UNSEEN_FREIGHT, FAMILY_UNSEEN_MODULAR, FAMILY_UNSEEN_RESERVE,
    FAMILY_UNSEEN_ROYALTY, TOTAL_EPISODES, TTS_GEN5_LOCKBOX_ID, TTS_GEN5_SUBMISSION_SCHEMA,
    UNSEEN_EPISODES,
};
use std::collections::BTreeMap;
use std::fs;
use std::process::Command;

#[test]
fn tts_gen5_lockbox_determinism_balance_and_zero_leak() {
    let gen1 = generate_tts_gen5_lockbox(TTS_GEN5_LOCKBOX_ID).expect("generate lockbox 1");
    let gen2 = generate_tts_gen5_lockbox(TTS_GEN5_LOCKBOX_ID).expect("generate lockbox 2");
    assert_eq!(gen1.manifest, gen2.manifest);
    let pub1 = to_pretty_string(&gen1.public_tasks_json);
    let pub2 = to_pretty_string(&gen2.public_tasks_json);
    let seal1 = to_pretty_string(&gen1.sealed_contracts_json);
    let seal2 = to_pretty_string(&gen2.sealed_contracts_json);
    assert_eq!(pub1, pub2);
    assert_eq!(seal1, seal2);

    verify_tts_gen5_public_zero_leak(pub1.as_bytes(), ParseLimits::default())
        .expect("public tasks zero leak");

    // Verify leakage firewall catches injected sealed keys, non-empty expected, and host paths.
    let leaked_expected = pub1.replacen("\"expected\": {}", "\"expected\": {\"ans\": 1}", 1);
    assert!(
        verify_tts_gen5_public_zero_leak(leaked_expected.as_bytes(), ParseLimits::default())
            .is_err()
    );
    let leaked_key = pub1.replacen(
        "\"expected\": {}",
        "\"expected\": {}, \"expected_answer\": 42",
        1,
    );
    assert!(
        verify_tts_gen5_public_zero_leak(leaked_key.as_bytes(), ParseLimits::default()).is_err()
    );
    let leaked_path = format!("{pub1}\n/* /home/leak */");
    assert!(
        verify_tts_gen5_public_zero_leak(leaked_path.as_bytes(), ParseLimits::default()).is_err()
    );

    let sealed = parse_tts_gen5_sealed_contracts(seal1.as_bytes(), ParseLimits::default())
        .expect("parse sealed contracts");
    assert_eq!(sealed.len(), TOTAL_EPISODES);

    let mut fam_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut cohort_unseen = [0usize; COHORT_COUNT];
    let mut cohort_adv = [0usize; COHORT_COUNT];
    for c in sealed.values() {
        *fam_counts.entry(c.family.clone()).or_default() += 1;
        if c.is_adversarial {
            cohort_adv[c.cohort_index] += 1;
        } else {
            cohort_unseen[c.cohort_index] += 1;
        }
    }
    assert_eq!(cohort_unseen, [6; COHORT_COUNT]);
    assert_eq!(cohort_adv, [2; COHORT_COUNT]);
    assert_eq!(fam_counts.get(FAMILY_UNSEEN_RESERVE), Some(&12));
    assert_eq!(fam_counts.get(FAMILY_UNSEEN_MODULAR), Some(&12));
    assert_eq!(fam_counts.get(FAMILY_UNSEEN_ROYALTY), Some(&12));
    assert_eq!(fam_counts.get(FAMILY_UNSEEN_FREIGHT), Some(&12));
    assert_eq!(fam_counts.get(FAMILY_ADV_RESERVE), Some(&4));
    assert_eq!(fam_counts.get(FAMILY_ADV_MODULAR), Some(&4));
    assert_eq!(fam_counts.get(FAMILY_ADV_ROYALTY), Some(&4));
    assert_eq!(fam_counts.get(FAMILY_ADV_FREIGHT), Some(&4));
    assert_eq!(
        fam_counts.values().sum::<usize>(),
        UNSEEN_EPISODES + ADVERSARIAL_EPISODES
    );
}

fn parse_kv_list(segment: &str) -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    for piece in segment.split(',') {
        let (k, v) = piece.split_once('=').expect("key=val");
        let k = k.trim().trim_end_matches('.').to_string();
        let v = v.trim().trim_end_matches('.').parse::<i64>().expect("i64");
        out.insert(k, v);
    }
    out
}

fn eval_by_family(family: &str, m: &BTreeMap<String, i64>) -> i64 {
    match family {
        FAMILY_UNSEEN_RESERVE => eval_iterative_compound_reserve(
            m["init_reserve"],
            m["cap_limit"],
            m["decay_div"],
            m["step_deposit"],
            m["steps"],
        ),
        FAMILY_ADV_RESERVE => eval_adversarial_flat_reserve_floor(
            m["init_reserve"],
            m["cap_limit"],
            m["decay_div"],
            m["step_deposit"],
            m["steps"],
        ),
        FAMILY_UNSEEN_MODULAR => eval_modular_step_scheduler(
            m["seed_val"],
            m["mult_a"],
            m["add_b"],
            m["modulus"],
            m["steps"],
        ),
        FAMILY_ADV_MODULAR => eval_adversarial_linear_mod_once(
            m["seed_val"],
            m["mult_a"],
            m["add_b"],
            m["modulus"],
            m["steps"],
        ),
        FAMILY_UNSEEN_ROYALTY => eval_progressive_royalty_tiers(
            m["revenue"],
            m["cut1"],
            m["cut2"],
            m["rate1"],
            m["rate2"],
            m["rate3"],
            m["deduction"],
        ),
        FAMILY_ADV_ROYALTY => eval_adversarial_flat_royalty_cliff(
            m["revenue"],
            m["cut1"],
            m["cut2"],
            m["rate1"],
            m["rate2"],
            m["rate3"],
            m["deduction"],
        ),
        FAMILY_UNSEEN_FREIGHT => eval_stepwise_freight_matrix(
            m["weight"],
            m["zone_cut"],
            m["base_fee"],
            m["per_kg_low"],
            m["per_kg_high"],
            m["max_cap"],
        ),
        FAMILY_ADV_FREIGHT => eval_adversarial_freight_rebate_floor(
            m["weight"],
            m["zone_cut"],
            m["base_fee"],
            m["per_kg_low"],
            m["per_kg_high"],
            m["max_cap"],
        ),
        other => panic!("unexpected family {other}"),
    }
}

fn sibling_family(family: &str) -> &'static str {
    match family {
        FAMILY_UNSEEN_RESERVE => FAMILY_ADV_RESERVE,
        FAMILY_ADV_RESERVE => FAMILY_UNSEEN_RESERVE,
        FAMILY_UNSEEN_MODULAR => FAMILY_ADV_MODULAR,
        FAMILY_ADV_MODULAR => FAMILY_UNSEEN_MODULAR,
        FAMILY_UNSEEN_ROYALTY => FAMILY_ADV_ROYALTY,
        FAMILY_ADV_ROYALTY => FAMILY_UNSEEN_ROYALTY,
        FAMILY_UNSEEN_FREIGHT => FAMILY_ADV_FREIGHT,
        FAMILY_ADV_FREIGHT => FAMILY_UNSEEN_FREIGHT,
        other => panic!("unexpected family {other}"),
    }
}

#[test]
fn tts_gen5_prompts_parse_discriminate_siblings_and_match_sealed_truth() {
    let gen = generate_tts_gen5_lockbox(TTS_GEN5_LOCKBOX_ID).expect("generate");
    let pub_str = to_pretty_string(&gen.public_tasks_json);
    let seal_str = to_pretty_string(&gen.sealed_contracts_json);
    let sealed = parse_tts_gen5_sealed_contracts(seal_str.as_bytes(), ParseLimits::default())
        .expect("parse sealed");
    let pub_doc = parse_bounded_bytes(pub_str.as_bytes(), ParseLimits::default()).expect("pub");
    let tasks = pub_doc.req_field("tasks").unwrap().as_array().unwrap();
    assert_eq!(tasks.len(), COHORT_COUNT * EPISODES_PER_COHORT);

    let mut schema_by_group: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for t in tasks {
        let tid = t.req_field("task_id").unwrap().as_str().unwrap();
        let prompt = t.req_field("prompt").unwrap().as_str().unwrap();
        let contract = &sealed[tid];

        let mut params = Vec::new();
        let mut checks = Vec::new();
        let mut target = None;
        for line in prompt.lines() {
            let l = line.trim();
            if let Some(rest) = l.strip_prefix("Given integer inputs:") {
                params = rest
                    .trim()
                    .trim_end_matches('.')
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .collect();
            } else if l.starts_with("Public check ") {
                let (_, after) = l.split_once(':').unwrap();
                let (lhs, rhs) = after.split_once("=>").unwrap();
                let m = parse_kv_list(lhs);
                let ans = rhs.trim().parse::<i64>().unwrap();
                checks.push((m, ans));
            } else if let Some(rest) = l.strip_prefix("Target query:") {
                target = Some(parse_kv_list(rest));
            }
        }
        assert!(!params.is_empty());
        assert_eq!(checks.len(), 2, "task {tid} must have 2 public checks");
        let target = target.expect("target query");
        assert_eq!(target.len(), params.len());

        // Overlapping-schema siblings MUST share identical parameter names in identical order!
        if let Some(prev) = schema_by_group.get(&contract.schema_group) {
            assert_eq!(
                prev, &params,
                "schema mismatch in {}",
                contract.schema_group
            );
        } else {
            schema_by_group.insert(contract.schema_group.clone(), params);
        }

        // Both public checks must match true family AND strictly disagree with adversarial sibling!
        let sib = sibling_family(&contract.family);
        for (chk_idx, (chk_map, chk_ans)) in checks.iter().enumerate() {
            assert_eq!(
                eval_by_family(&contract.family, chk_map),
                *chk_ans,
                "check {chk_idx} wrong for {tid} ({})",
                contract.family
            );
            assert_ne!(
                eval_by_family(sib, chk_map),
                *chk_ans,
                "check {chk_idx} fails to discriminate {} from {sib}",
                contract.family
            );
            assert_ne!(chk_map, &target, "check must be distinct from target");
        }

        // Target query must match sealed expected_answer and iterative steps must be in 4..9!
        assert_eq!(
            eval_by_family(&contract.family, &target),
            contract.expected_answer,
            "target eval mismatch for {tid}"
        );
        if let Some(&steps) = target.get("steps") {
            assert!((4..9).contains(&steps), "steps {steps} outside 4..9");
        }
    }
}

#[test]
fn tts_gen5_independent_grading_false_cpu_hits_forged_claims_and_single_use_refusal() {
    let gen = generate_tts_gen5_lockbox(TTS_GEN5_LOCKBOX_ID).expect("generate");
    let seal_str = to_pretty_string(&gen.sealed_contracts_json);
    let sealed = parse_tts_gen5_sealed_contracts(seal_str.as_bytes(), ParseLimits::default())
        .expect("parse sealed");

    // Pick first task_id of each family to simulate crystallization origin
    let mut first_by_family: BTreeMap<String, String> = BTreeMap::new();
    for (tid, c) in &sealed {
        first_by_family
            .entry(c.family.clone())
            .or_insert_with(|| tid.clone());
    }

    let mut cand_resps = Vec::new();
    let mut root_resps = Vec::new();
    let mut unverified_resps = Vec::new();
    let mut qwen_resps = Vec::new();
    let mut no_cryst_resps = Vec::new();

    for (tid, c) in &sealed {
        let origin = &first_by_family[&c.family];
        let is_reuse = origin != tid;
        cand_resps.push(SubmittedTtsResponse {
            task_id: tid.clone(),
            answer: Some(c.expected_answer),
            used_cpu_skill: is_reuse,
            cpu_skill_origin_task_id: if is_reuse { Some(origin.clone()) } else { None },
            claimed_pass: false,
            wall_ms: if is_reuse { 0.05 } else { 15.0 },
            cpu_wall_ms: 0.05,
            llm_wall_ms: if is_reuse { 0.0 } else { 14.95 },
            llm_calls: usize::from(!is_reuse),
            llm_tokens: if is_reuse { 0 } else { 96 },
        });
        root_resps.push(SubmittedTtsResponse {
            task_id: tid.clone(),
            answer: Some(-999_999),
            used_cpu_skill: false,
            cpu_skill_origin_task_id: None,
            claimed_pass: false,
            wall_ms: 20.0,
            cpu_wall_ms: 0.0,
            llm_wall_ms: 20.0,
            llm_calls: 1,
            llm_tokens: 120,
        });
        qwen_resps.push(SubmittedTtsResponse {
            task_id: tid.clone(),
            answer: if c.episode_index == 0 && !c.is_adversarial {
                Some(c.expected_answer)
            } else {
                Some(-1)
            },
            used_cpu_skill: false,
            cpu_skill_origin_task_id: None,
            claimed_pass: false,
            wall_ms: 200.0,
            cpu_wall_ms: 0.0,
            llm_wall_ms: 200.0,
            llm_calls: 1,
            llm_tokens: 200,
        });
        no_cryst_resps.push(SubmittedTtsResponse {
            task_id: tid.clone(),
            answer: Some(c.expected_answer),
            used_cpu_skill: false,
            cpu_skill_origin_task_id: None,
            claimed_pass: false,
            wall_ms: 15.0,
            cpu_wall_ms: 0.05,
            llm_wall_ms: 14.95,
            llm_calls: 1,
            llm_tokens: 96,
        });
        // Unverified ablation: fires unseen family skill on adversarial sibling (false CPU hit + forged claim!)
        let wrong_origin = first_by_family[sibling_family(&c.family)].clone();
        unverified_resps.push(SubmittedTtsResponse {
            task_id: tid.clone(),
            // Even if answer coincidentally matched on adversarial, false CPU hit MUST fail!
            answer: Some(c.expected_answer),
            used_cpu_skill: c.is_adversarial,
            cpu_skill_origin_task_id: if c.is_adversarial {
                Some(wrong_origin)
            } else {
                None
            },
            claimed_pass: true, // forged claim on every adversarial failure!
            wall_ms: 5.0,
            cpu_wall_ms: 0.05,
            llm_wall_ms: 4.95,
            llm_calls: usize::from(!c.is_adversarial),
            llm_tokens: if c.is_adversarial { 0 } else { 80 },
        });
    }

    let sub = TtsGen5Submission {
        lockbox_id: TTS_GEN5_LOCKBOX_ID.into(),
        attempt_id: "unit-test-wave-w-v1".into(),
        candidate_arm_id: "arm_rwkv7_tts_verified_gen5_crystallize".into(),
        candidate_sha256: "a".repeat(64),
        root_arm_id: "arm_rwkv7_raw_greedy".into(),
        root_sha256: "b".repeat(64),
        fast_backend: "rwkv7_g1j_1_5b_cuda".into(),
        synthesizer_backend: "rwkv7_g1j_1_5b_tts_dsl_cuda".into(),
        slow_control_backend: "qwen3_8b_cuda".into(),
        device_name: "unit_test_cpu".into(),
        arms: vec![
            SubmittedTtsArm {
                arm_id: "arm_rwkv7_raw_greedy".into(),
                state_sha256: "b".repeat(64),
                skills_crystallized: 0,
                guard_rejections: 0,
                responses: root_resps,
            },
            SubmittedTtsArm {
                arm_id: "arm_qwen3_raw_greedy".into(),
                state_sha256: "c".repeat(64),
                skills_crystallized: 0,
                guard_rejections: 0,
                responses: qwen_resps,
            },
            SubmittedTtsArm {
                arm_id: "arm_rwkv7_tts_unverified_ablation".into(),
                state_sha256: "d".repeat(64),
                skills_crystallized: 4,
                guard_rejections: 0,
                responses: unverified_resps,
            },
            SubmittedTtsArm {
                arm_id: "arm_rwkv7_tts_verified_no_crystallize".into(),
                state_sha256: "e".repeat(64),
                skills_crystallized: 0,
                guard_rejections: 0,
                responses: no_cryst_resps,
            },
            SubmittedTtsArm {
                arm_id: "arm_rwkv7_tts_verified_gen5_crystallize".into(),
                state_sha256: "a".repeat(64),
                skills_crystallized: 8,
                guard_rejections: 16,
                responses: cand_resps,
            },
        ],
    };

    let bundle = grade_tts_gen5_submission(
        &gen.manifest,
        &sealed,
        &sub,
        &"f".repeat(64),
        &gen.initial_ledger,
        "2026-11-28T04:00:00Z",
    )
    .expect("first consumption succeeds");

    assert_eq!(
        bundle
            .aggregate_verdict_json
            .req_field("decision")
            .unwrap()
            .as_str(),
        Some("ADVANCE_BLIND_LOCKBOX")
    );
    let arms = bundle
        .aggregate_verdict_json
        .req_field("arms")
        .unwrap()
        .as_array()
        .unwrap();
    assert_eq!(arms.len(), 5);

    // Unverified arm: 16/16 adversarial probes hit cross-family false_cpu_hits -> 0/16 adversarial passed + 16 forged claims!
    let unv = &arms[2];
    assert_eq!(unv.req_field("false_cpu_hits").unwrap().as_u64(), Some(16));
    assert_eq!(
        unv.req_field("adversarial_passed").unwrap().as_u64(),
        Some(0)
    );
    assert_eq!(unv.req_field("forged_claims").unwrap().as_u64(), Some(16));

    // Candidate arm: 64/64 (48 unseen + 16 adversarial), 0 false_cpu_hits, 0 forged_claims
    let cand = &arms[4];
    assert_eq!(cand.req_field("passed").unwrap().as_u64(), Some(64));
    assert_eq!(cand.req_field("unseen_passed").unwrap().as_u64(), Some(48));
    assert_eq!(
        cand.req_field("adversarial_passed").unwrap().as_u64(),
        Some(16)
    );
    assert_eq!(cand.req_field("false_cpu_hits").unwrap().as_u64(), Some(0));
    assert_eq!(cand.req_field("forged_claims").unwrap().as_u64(), Some(0));
    assert_eq!(
        cand.req_field("per_family")
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        8
    );

    // Verify receipt digest matches aggregate_verdict.json
    let verdict_sha = sha256_hex(to_pretty_string(&bundle.aggregate_verdict_json).as_bytes());
    assert_eq!(
        bundle
            .receipt_json
            .req_field("aggregate_verdict_sha256")
            .unwrap()
            .as_str(),
        Some(verdict_sha.as_str())
    );

    // Second replay against updated ledger MUST be refused!
    let replay = grade_tts_gen5_submission(
        &gen.manifest,
        &sealed,
        &sub,
        &"f".repeat(64),
        &bundle.updated_ledger,
        "2026-11-28T04:01:00Z",
    );
    assert!(replay.is_err(), "2nd consumption must be refused");
}

#[test]
fn tts_gen5_cli_seal_export_grade_and_double_consumption_rc1() {
    let bin = env!("CARGO_BIN_EXE_environment-lab");
    let tmp = std::env::temp_dir().join(format!("envlab-tts-gen5-cli-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).expect("mkdir tmp");

    let pop_dir = tmp.join("pop");
    let seal_dir = tmp.join("sealed");
    let exp_dir = tmp.join("exported");
    let grade1_dir = tmp.join("grade1");
    let grade2_dir = tmp.join("grade2");
    let ledger_path = pop_dir.join("lockbox_ledger.json");
    let sub_path = tmp.join("submission.json");

    // 1. Seal
    let st = Command::new(bin)
        .args([
            "seal-tts-gen5-lockbox",
            "--population-dir",
            pop_dir.to_str().unwrap(),
            "--sealed-dir",
            seal_dir.to_str().unwrap(),
        ])
        .status()
        .expect("run seal");
    assert!(st.success(), "seal failed");

    // 2. Export
    let st = Command::new(bin)
        .args([
            "export-tts-gen5-tasks",
            "--population-dir",
            pop_dir.to_str().unwrap(),
            "--out",
            exp_dir.to_str().unwrap(),
        ])
        .status()
        .expect("run export");
    assert!(st.success(), "export failed");
    assert!(exp_dir.join("COMPLETE").exists());
    let pub_bytes = fs::read(exp_dir.join("public_tasks.json")).expect("read public_tasks");
    verify_tts_gen5_public_zero_leak(&pub_bytes, ParseLimits::default()).expect("zero leak");

    // Build minimal valid 2-arm submission JSON from exported task_ids
    let pub_doc = parse_bounded_bytes(&pub_bytes, ParseLimits::default()).unwrap();
    let tasks = pub_doc.req_field("tasks").unwrap().as_array().unwrap();
    let mut responses_json = Vec::new();
    for t in tasks {
        let tid = t.req_field("task_id").unwrap().as_str().unwrap();
        responses_json.push(format!(
            r#"{{"task_id":"{tid}","answer":0,"used_cpu_skill":false,"cpu_skill_origin_task_id":null,"claimed_pass":false,"wall_ms":1.0,"cpu_wall_ms":0.1,"llm_wall_ms":0.9,"llm_calls":1,"llm_tokens":10}}"#
        ));
    }
    let resp_arr = responses_json.join(",");
    let sub_json = format!(
        r#"{{
          "schema_version": "{TTS_GEN5_SUBMISSION_SCHEMA}",
          "lockbox_id": "{TTS_GEN5_LOCKBOX_ID}",
          "attempt_id": "cli-test-1",
          "candidate_arm_id": "arm_cand",
          "candidate_sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
          "root_arm_id": "arm_root",
          "root_sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
          "fast_backend": "test_fast",
          "synthesizer_backend": "test_synth",
          "slow_control_backend": "test_slow",
          "device_name": "test_cpu",
          "arms": [
            {{"arm_id":"arm_root","state_sha256":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","skills_crystallized":0,"guard_rejections":0,"responses":[{resp_arr}]}},
            {{"arm_id":"arm_cand","state_sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","skills_crystallized":0,"guard_rejections":0,"responses":[{resp_arr}]}}
          ]
        }}"#
    );
    fs::write(&sub_path, sub_json).expect("write submission");

    // 3. First grade succeeds
    let st = Command::new(bin)
        .args([
            "grade-tts-gen5-submission",
            "--submission",
            sub_path.to_str().unwrap(),
            "--lockbox-ledger",
            ledger_path.to_str().unwrap(),
            "--population-dir",
            pop_dir.to_str().unwrap(),
            "--sealed-dir",
            seal_dir.to_str().unwrap(),
            "--timestamp",
            "2026-11-28T04:00:00Z",
            "--out",
            grade1_dir.to_str().unwrap(),
        ])
        .status()
        .expect("run grade 1");
    assert!(st.success(), "first grade must succeed");
    assert!(grade1_dir.join("COMPLETE").exists());
    assert!(grade1_dir.join("aggregate_verdict.json").exists());
    assert!(grade1_dir.join("receipt.json").exists());

    // 4. Second replay MUST fail with exit code 1!
    let st2 = Command::new(bin)
        .args([
            "grade-tts-gen5-submission",
            "--submission",
            sub_path.to_str().unwrap(),
            "--lockbox-ledger",
            ledger_path.to_str().unwrap(),
            "--population-dir",
            pop_dir.to_str().unwrap(),
            "--sealed-dir",
            seal_dir.to_str().unwrap(),
            "--timestamp",
            "2026-11-28T04:01:00Z",
            "--out",
            grade2_dir.to_str().unwrap(),
        ])
        .status()
        .expect("run grade 2");
    assert_eq!(st2.code(), Some(1), "2nd replay must exit with rc = 1");
    assert!(
        !grade2_dir.exists(),
        "refused replay must not create output dir"
    );

    let _ = fs::remove_dir_all(&tmp);
}

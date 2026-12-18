use environment_lab::json::{to_pretty_string, JsonValue, ParseLimits};
use environment_lab::sha256::sha256_hex;
use environment_lab::zero_chk_sym_lockbox::{
    eval_v4_fusion_magnet_balancer, eval_v4_geothermal_steam_manifold,
    eval_v4_lunar_cryo_bus_dispatch, eval_v4_satellite_band_scheduler,
    generate_zero_chk_sym_lockbox, grade_zero_chk_sym_submission,
    parse_zero_chk_sym_sealed_contracts, parse_zero_chk_sym_submission,
    verify_zero_chk_sym_public_zero_leak, ALL_FAMILIES, ALL_FAMILIES_V2, ALL_FAMILIES_V3,
    ALL_FAMILIES_V4, COHORT_COUNT, EPISODES_PER_COHORT, FAMILY_V4_FUSION_MAGNET,
    FAMILY_V4_GEOTHERMAL_STEAM, FAMILY_V4_LUNAR_CRYO_BUS, FAMILY_V4_SATELLITE_BAND, TOTAL_EPISODES,
    ZERO_CHK_SYM_LOCKBOX_ID, ZERO_CHK_SYM_LOCKBOX_ID_V2, ZERO_CHK_SYM_LOCKBOX_ID_V3,
    ZERO_CHK_SYM_LOCKBOX_ID_V4, ZERO_CHK_SYM_SUBMISSION_SCHEMA,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "envlab-zchk-sym-v4-test-{tag}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn make_v4_four_arm_submission_bytes(
    sealed: &BTreeMap<String, environment_lab::zero_chk_sym_lockbox::SealedZeroChkSymContract>,
    inject_false_consensus: bool,
) -> Vec<u8> {
    let mut raw_resps = Vec::new();
    let mut qwen_single_resps = Vec::new();
    let mut fuzz_cross_resps = Vec::new();
    let mut egglog_cross_resps = Vec::new();

    for (idx, (tid, c)) in sealed.iter().enumerate() {
        let mk = |ans: Option<i64>,
                  abstained: bool,
                  cons: bool,
                  formal: bool,
                  fuzz_only: bool,
                  rep: usize,
                  calls: usize| {
            let mut m = BTreeMap::new();
            m.insert("task_id".into(), JsonValue::String(tid.clone()));
            m.insert(
                "answer".into(),
                ans.map(JsonValue::Int).unwrap_or(JsonValue::Null),
            );
            m.insert("abstained".into(), JsonValue::Bool(abstained));
            m.insert("consensus_reached".into(), JsonValue::Bool(cons));
            m.insert("formal_egraph_proved".into(), JsonValue::Bool(formal));
            m.insert("fuzz_only_agreed".into(), JsonValue::Bool(fuzz_only));
            m.insert("claimed_pass".into(), JsonValue::Bool(false));
            m.insert("repair_rounds".into(), JsonValue::Uint(rep as u64));
            m.insert("wall_ms".into(), JsonValue::Float(140.0));
            m.insert("llm_calls".into(), JsonValue::Uint(calls as u64));
            m.insert("llm_tokens".into(), JsonValue::Uint(480));
            JsonValue::Object(m)
        };

        // Arm 1: Raw Inkling (0/32)
        raw_resps.push(mk(
            Some(c.expected_answer + 23),
            false,
            false,
            false,
            false,
            0,
            1,
        ));

        // Arm 2: Standalone Qwen3-8B Python-AST (24/32)
        let qwen_ok = idx % 4 != 0;
        qwen_single_resps.push(mk(
            Some(if qwen_ok {
                c.expected_answer
            } else {
                c.expected_answer + 9
            }),
            false,
            false,
            false,
            false,
            0,
            1,
        ));

        // Arm 3: Fuzz-only cross-model baseline (28/32 passed, 2 false consensus, 2 abstained)
        if idx == 0 || idx == 8 {
            fuzz_cross_resps.push(mk(
                Some(c.expected_answer + 13),
                false,
                true,
                false,
                true,
                0,
                2,
            ));
        } else if idx == 15 || idx == 31 {
            fuzz_cross_resps.push(mk(None, true, false, false, false, 1, 4));
        } else {
            fuzz_cross_resps.push(mk(Some(c.expected_answer), false, true, false, true, 0, 2));
        }

        // Arm 4: Egglog formal equivalence cross-model (32/32 or 31/32 + 1 false consensus if injected)
        if inject_false_consensus && idx == 0 {
            egglog_cross_resps.push(mk(
                Some(c.expected_answer + 77),
                false,
                true,
                false,
                true,
                0,
                2,
            ));
        } else {
            let is_formal = idx < 30;
            egglog_cross_resps.push(mk(
                Some(c.expected_answer),
                false,
                true,
                is_formal,
                !is_formal,
                usize::from(idx % 8 == 0),
                if idx % 8 == 0 { 4 } else { 2 },
            ));
        }
    }

    let make_arm = |arm_id: &str,
                    resps: Vec<JsonValue>,
                    diff_dis: u64,
                    formal_proofs: u64,
                    fuzz_only: u64,
                    egraph_dis: u64,
                    egraph_rep: u64,
                    rep_dis: u64,
                    rep_flt: u64| {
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
            JsonValue::Uint(diff_dis),
        );
        am.insert(
            "formal_egraph_proofs".into(),
            JsonValue::Uint(formal_proofs),
        );
        am.insert("fuzz_only_agreements".into(), JsonValue::Uint(fuzz_only));
        am.insert(
            "egraph_disagreements_caught".into(),
            JsonValue::Uint(egraph_dis),
        );
        am.insert(
            "egraph_diff_repairs_succeeded".into(),
            JsonValue::Uint(egraph_rep),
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
        JsonValue::String(ZERO_CHK_SYM_LOCKBOX_ID_V4.into()),
    );
    root.insert(
        "attempt_id".into(),
        JsonValue::String("wave-e1-test-attempt".into()),
    );
    root.insert(
        "candidate_arm_id".into(),
        JsonValue::String("arm_e1_egglog_formal_cross_model".into()),
    );
    root.insert(
        "candidate_sha256".into(),
        JsonValue::String(sha256_hex(b"cand-e1")),
    );
    root.insert(
        "root_arm_id".into(),
        JsonValue::String("arm_e1_raw_inkling_480".into()),
    );
    root.insert(
        "root_sha256".into(),
        JsonValue::String(sha256_hex(b"root-e1")),
    );
    root.insert(
        "model_name".into(),
        JsonValue::String("Inkling-2-Mini-UD-Q4_K_M + Qwen3-8B".into()),
    );
    root.insert(
        "model_sha256".into(),
        JsonValue::String(sha256_hex(b"cross-model-e1")),
    );
    root.insert(
        "engine_name".into(),
        JsonValue::String("llama.cpp + swarm-cuda + pure-rust-egglog".into()),
    );
    root.insert(
        "device_name".into(),
        JsonValue::String("NVIDIA GB10".into()),
    );
    root.insert("max_new_tokens".into(), JsonValue::Uint(480));
    root.insert(
        "arms".into(),
        JsonValue::Array(vec![
            make_arm("arm_e1_raw_inkling_480", raw_resps, 0, 0, 0, 0, 0, 0, 0),
            make_arm(
                "arm_e1_qwen3_single_py",
                qwen_single_resps,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ),
            make_arm(
                "arm_e1_fuzz_only_cross_model",
                fuzz_cross_resps,
                4,
                0,
                30,
                0,
                0,
                2,
                0,
            ),
            make_arm(
                "arm_e1_egglog_formal_cross_model",
                egglog_cross_resps,
                4,
                30,
                2,
                4,
                4,
                4,
                0,
            ),
        ]),
    );
    to_pretty_string(&JsonValue::Object(root)).into_bytes()
}

#[test]
fn v4_lockbox_is_zero_check_indented_balanced_and_100pct_disjoint_from_v1_v2_v3() {
    let v1 = generate_zero_chk_sym_lockbox(ZERO_CHK_SYM_LOCKBOX_ID).expect("generate v1");
    let v2 = generate_zero_chk_sym_lockbox(ZERO_CHK_SYM_LOCKBOX_ID_V2).expect("generate v2");
    let v3 = generate_zero_chk_sym_lockbox(ZERO_CHK_SYM_LOCKBOX_ID_V3).expect("generate v3");
    let v4 = generate_zero_chk_sym_lockbox(ZERO_CHK_SYM_LOCKBOX_ID_V4).expect("generate v4");

    assert_eq!(v4.manifest.lockbox_id, ZERO_CHK_SYM_LOCKBOX_ID_V4);
    assert_eq!(v4.manifest.cohort_count, COHORT_COUNT);
    assert_eq!(v4.manifest.episodes_per_cohort, EPISODES_PER_COHORT);
    assert_eq!(v4.manifest.total_episodes, TOTAL_EPISODES);
    assert_eq!(v4.manifest.public_checks_per_prompt, 0);
    assert_ne!(v4.manifest.seed, v1.manifest.seed);
    assert_ne!(v4.manifest.seed, v2.manifest.seed);
    assert_ne!(v4.manifest.seed, v3.manifest.seed);

    let f1: BTreeSet<&str> = ALL_FAMILIES.into_iter().collect();
    let f2: BTreeSet<&str> = ALL_FAMILIES_V2.into_iter().collect();
    let f3: BTreeSet<&str> = ALL_FAMILIES_V3.into_iter().collect();
    let f4: BTreeSet<&str> = ALL_FAMILIES_V4.into_iter().collect();
    assert!(f4.is_disjoint(&f1));
    assert!(f4.is_disjoint(&f2));
    assert!(f4.is_disjoint(&f3));
    assert!(f4.contains(FAMILY_V4_LUNAR_CRYO_BUS));
    assert!(f4.contains(FAMILY_V4_GEOTHERMAL_STEAM));
    assert!(f4.contains(FAMILY_V4_SATELLITE_BAND));
    assert!(f4.contains(FAMILY_V4_FUSION_MAGNET));

    let pub_v4_str = to_pretty_string(&v4.public_tasks_json);
    verify_zero_chk_sym_public_zero_leak(
        pub_v4_str.as_bytes(),
        Some(&v4.manifest),
        ParseLimits::default(),
    )
    .expect("v4 public tasks must pass zero-leak & zero-check");

    let mut prior_ids = BTreeSet::new();
    let mut prior_prompts = BTreeSet::new();
    for doc in [
        &v1.public_tasks_json,
        &v2.public_tasks_json,
        &v3.public_tasks_json,
    ] {
        for t in doc.req_field("tasks").unwrap().as_array().unwrap() {
            prior_ids.insert(t.req_field("task_id").unwrap().as_str().unwrap());
            prior_prompts.insert(t.req_field("prompt").unwrap().as_str().unwrap());
        }
    }

    let v4_tasks = v4
        .public_tasks_json
        .req_field("tasks")
        .unwrap()
        .as_array()
        .unwrap();
    assert_eq!(v4_tasks.len(), 32);
    let mut indented_2sp = 0usize;
    let mut indented_4sp = 0usize;
    for t in v4_tasks {
        let tid = t.req_field("task_id").unwrap().as_str().unwrap();
        let prompt = t.req_field("prompt").unwrap().as_str().unwrap();
        assert!(tid.starts_with("zchk_sym_v4_"));
        assert!(!prior_ids.contains(tid), "v4 task_id `{tid}` overlapped");
        assert!(!prior_prompts.contains(prompt), "v4 prompt overlapped");
        if prompt.contains("\n  - ") {
            indented_2sp += 1;
        }
        if prompt.contains("\n    - ") {
            indented_4sp += 1;
        }
    }
    // ALL 32 prompts must preserve 2-space nested bullet indentation, and BOTH nested dispatch families (16/32) must preserve 4-space nested bullet indentation!
    assert_eq!(
        indented_2sp, 32,
        "all 32 v4 prompts must preserve 2-space indentation"
    );
    assert_eq!(
        indented_4sp, 16,
        "16 nested dispatch v4 prompts must preserve 4-space indentation"
    );

    // Verify reference evaluators are positive and well-defined
    assert!(eval_v4_lunar_cryo_bus_dispatch(250, 210, 9, 120, 360, 175, 22, 48, 680) > 0);
    assert!(eval_v4_geothermal_steam_manifold(260, 220, 9, 130, 380, 180, 18, 52, 710) > 0);
    assert!(eval_v4_satellite_band_scheduler(140, 220, 10, 420, 75, 90, 380, 12, 95) > 0);
    assert!(eval_v4_fusion_magnet_balancer(150, 240, 10, 95, 110, 65, 5, 480) > 0);
}

#[test]
fn v4_cli_seal_export_grade_tracks_egglog_metrics_and_refuses_second_replay_rc1() {
    let dir = temp_dir("cli-e2e");
    let pop_dir = dir.join("population");
    let sealed_dir = dir.join("sealed");
    let export_dir = dir.join("exported");
    let grade1_dir = dir.join("grade1");
    let grade2_dir = dir.join("grade2");
    let bin = env!("CARGO_BIN_EXE_environment-lab");

    let seal = Command::new(bin)
        .args([
            "seal-zero-chk-sym-lockbox",
            "--lockbox-id",
            ZERO_CHK_SYM_LOCKBOX_ID_V4,
        ])
        .arg("--population-dir")
        .arg(&pop_dir)
        .arg("--sealed-dir")
        .arg(&sealed_dir)
        .output()
        .expect("run seal");
    assert!(
        seal.status.success(),
        "seal failed: {}",
        String::from_utf8_lossy(&seal.stderr)
    );
    let ledger_path = sealed_dir.join("lockbox_ledger.json");
    assert!(
        ledger_path.is_file(),
        "v4 must place lockbox_ledger.json in sealed_dir"
    );

    let exp = Command::new(bin)
        .arg("export-zero-chk-sym-tasks")
        .arg("--population-dir")
        .arg(&pop_dir)
        .arg("--out")
        .arg(&export_dir)
        .output()
        .expect("run export");
    assert!(
        exp.status.success(),
        "export failed: {}",
        String::from_utf8_lossy(&exp.stderr)
    );
    assert!(export_dir.join("COMPLETE").is_file());

    let sealed_bytes = fs::read(sealed_dir.join("sealed_contracts.json")).unwrap();
    let sealed =
        parse_zero_chk_sym_sealed_contracts(&sealed_bytes, ParseLimits::default()).unwrap();
    let sub_bytes = make_v4_four_arm_submission_bytes(&sealed, false);
    let sub_path = dir.join("submission.json");
    fs::write(&sub_path, &sub_bytes).unwrap();

    let g1 = Command::new(bin)
        .arg("grade-zero-chk-sym-submission")
        .arg("--submission")
        .arg(&sub_path)
        .arg("--lockbox-ledger")
        .arg(&ledger_path)
        .arg("--population-dir")
        .arg(&pop_dir)
        .arg("--sealed-dir")
        .arg(&sealed_dir)
        .arg("--out")
        .arg(&grade1_dir)
        .output()
        .expect("run grade 1");
    assert!(
        g1.status.success(),
        "grade 1 failed: {}",
        String::from_utf8_lossy(&g1.stderr)
    );
    assert!(grade1_dir.join("COMPLETE").is_file());

    let verdict_raw = fs::read(grade1_dir.join("aggregate_verdict.json")).unwrap();
    let verdict =
        environment_lab::json::parse_bounded_bytes(&verdict_raw, ParseLimits::default()).unwrap();
    assert_eq!(
        verdict.req_field("decision").unwrap().as_str(),
        Some("ADVANCE_BLIND_LOCKBOX")
    );
    let arms = verdict.req_field("arms").unwrap().as_array().unwrap();
    let egg = arms
        .iter()
        .find(|a| {
            a.req_field("arm_id").unwrap().as_str() == Some("arm_e1_egglog_formal_cross_model")
        })
        .unwrap();
    assert_eq!(
        egg.req_field("formal_egraph_proofs").unwrap().as_u64(),
        Some(30)
    );
    assert_eq!(
        egg.req_field("fuzz_only_agreements").unwrap().as_u64(),
        Some(2)
    );
    assert_eq!(
        egg.req_field("egraph_disagreements_caught")
            .unwrap()
            .as_u64(),
        Some(4)
    );
    assert_eq!(
        egg.req_field("egraph_diff_repairs_succeeded")
            .unwrap()
            .as_u64(),
        Some(4)
    );
    assert_eq!(
        egg.req_field("false_consensus_count").unwrap().as_u64(),
        Some(0)
    );
    assert_eq!(
        egg.req_field("consensus_precision").unwrap().as_f64(),
        Some(1.0)
    );

    // 2nd replay MUST be refused with rc = 1 and NOT create grade2_dir!
    let g2 = Command::new(bin)
        .arg("grade-zero-chk-sym-submission")
        .arg("--submission")
        .arg(&sub_path)
        .arg("--lockbox-ledger")
        .arg(&ledger_path)
        .arg("--population-dir")
        .arg(&pop_dir)
        .arg("--sealed-dir")
        .arg(&sealed_dir)
        .arg("--out")
        .arg(&grade2_dir)
        .output()
        .expect("run grade 2");
    assert_eq!(g2.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&g2.stderr).contains("ALREADY been consumed"));
    assert!(!grade2_dir.exists());

    // False consensus blocks ADVANCE_BLIND_LOCKBOX
    let gen = generate_zero_chk_sym_lockbox(ZERO_CHK_SYM_LOCKBOX_ID_V4).unwrap();
    let bad_bytes = make_v4_four_arm_submission_bytes(&sealed, true);
    let bad_sub = parse_zero_chk_sym_submission(&bad_bytes, ParseLimits::default()).unwrap();
    let bad_res = grade_zero_chk_sym_submission(
        &gen.manifest,
        &sealed,
        &bad_sub,
        &sha256_hex(&bad_bytes),
        &gen.initial_ledger,
        "2026-11-28T23:00:00Z",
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
    let _ = fs::remove_dir_all(&dir);
}

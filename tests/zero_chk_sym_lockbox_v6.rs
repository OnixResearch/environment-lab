use environment_lab::json::{to_pretty_string, JsonValue, ParseLimits};
use environment_lab::prompt_lint::{lint_lockbox_pack, PROMPT_LINT_REPORT_SCHEMA};
use environment_lab::sha256::sha256_hex;
use environment_lab::zero_chk_sym_lockbox::{
    eval_v6_bioreactor_feed_controller, eval_v6_port_crane_berth_scheduler,
    eval_v6_quantum_cryocooler_balancer, eval_v6_tidal_turbine_governor,
    generate_zero_chk_sym_lockbox, grade_zero_chk_sym_submission,
    parse_zero_chk_sym_sealed_contracts, parse_zero_chk_sym_submission,
    verify_zero_chk_sym_public_zero_leak, ALL_FAMILIES, ALL_FAMILIES_V2, ALL_FAMILIES_V3,
    ALL_FAMILIES_V4, ALL_FAMILIES_V5, ALL_FAMILIES_V6, COHORT_COUNT, EPISODES_PER_COHORT,
    FAMILY_V6_BIOREACTOR_FEED, FAMILY_V6_PORT_CRANE, FAMILY_V6_QUANTUM_CRYO,
    FAMILY_V6_TIDAL_TURBINE, TOTAL_EPISODES, ZERO_CHK_SYM_LOCKBOX_ID, ZERO_CHK_SYM_LOCKBOX_ID_V2,
    ZERO_CHK_SYM_LOCKBOX_ID_V3, ZERO_CHK_SYM_LOCKBOX_ID_V4, ZERO_CHK_SYM_LOCKBOX_ID_V5,
    ZERO_CHK_SYM_LOCKBOX_ID_V6, ZERO_CHK_SYM_SUBMISSION_SCHEMA,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "envlab-zchk-sym-v6-test-{tag}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn make_v6_four_arm_submission_bytes(
    sealed: &BTreeMap<String, environment_lab::zero_chk_sym_lockbox::SealedZeroChkSymContract>,
    inject_false_consensus: bool,
) -> Vec<u8> {
    let mut raw_resps = Vec::new();
    let mut qwen_single_resps = Vec::new();
    let mut nothink_pair_resps = Vec::new();
    let mut capped_think_pair_resps = Vec::new();

    for (idx, (tid, c)) in sealed.iter().enumerate() {
        let mk = |ans: Option<i64>,
                  abstained: bool,
                  cons: bool,
                  formal: bool,
                  syn_diff: bool,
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
            m.insert(
                "formal_proof_syntactic_diff".into(),
                JsonValue::Bool(syn_diff),
            );
            m.insert("fuzz_only_agreed".into(), JsonValue::Bool(fuzz_only));
            m.insert("claimed_pass".into(), JsonValue::Bool(false));
            m.insert("repair_rounds".into(), JsonValue::Uint(rep as u64));
            m.insert("wall_ms".into(), JsonValue::Float(140.0));
            m.insert("llm_calls".into(), JsonValue::Uint(calls as u64));
            m.insert("llm_tokens".into(), JsonValue::Uint(640));
            JsonValue::Object(m)
        };

        raw_resps.push(mk(
            Some(c.expected_answer + 31),
            false,
            false,
            false,
            false,
            false,
            0,
            1,
        ));

        qwen_single_resps.push(mk(
            Some(c.expected_answer),
            false,
            false,
            false,
            false,
            false,
            0,
            1,
        ));

        if c.family == FAMILY_V6_QUANTUM_CRYO {
            nothink_pair_resps.push(mk(None, true, false, false, false, false, 1, 4));
        } else {
            nothink_pair_resps.push(mk(
                Some(c.expected_answer),
                false,
                true,
                true,
                false,
                false,
                0,
                2,
            ));
        }

        if inject_false_consensus && idx == 0 {
            capped_think_pair_resps.push(mk(
                Some(c.expected_answer + 73),
                false,
                true,
                false,
                false,
                true,
                0,
                2,
            ));
        } else {
            capped_think_pair_resps.push(mk(
                Some(c.expected_answer),
                false,
                true,
                true,
                true,
                false,
                usize::from(idx % 8 == 0),
                if idx % 8 == 0 { 4 } else { 2 },
            ));
        }
    }

    #[allow(clippy::too_many_arguments)]
    let make_arm = |arm_id: &str,
                    resps: Vec<JsonValue>,
                    diff_dis: u64,
                    formal_proofs: u64,
                    formal_syn_diff: u64,
                    fuzz_only: u64,
                    egraph_dis: u64,
                    egraph_beyond_12: u64,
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
        am.insert(
            "formal_proofs_with_syntactic_diff".into(),
            JsonValue::Uint(formal_syn_diff),
        );
        am.insert("fuzz_only_agreements".into(), JsonValue::Uint(fuzz_only));
        am.insert(
            "egraph_disagreements_caught".into(),
            JsonValue::Uint(egraph_dis),
        );
        am.insert(
            "egraph_caught_beyond_12_fuzz".into(),
            JsonValue::Uint(egraph_beyond_12),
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
        JsonValue::String(ZERO_CHK_SYM_LOCKBOX_ID_V6.into()),
    );
    root.insert(
        "attempt_id".into(),
        JsonValue::String("wave-e4b-test-attempt".into()),
    );
    root.insert(
        "candidate_arm_id".into(),
        JsonValue::String("arm_e4b_egglog_capped_think_pair".into()),
    );
    root.insert(
        "candidate_sha256".into(),
        JsonValue::String(sha256_hex(b"cand-e4b")),
    );
    root.insert(
        "root_arm_id".into(),
        JsonValue::String("arm_e4b_raw_inkling_nothink".into()),
    );
    root.insert(
        "root_sha256".into(),
        JsonValue::String(sha256_hex(b"root-e4b")),
    );
    root.insert(
        "model_name".into(),
        JsonValue::String("Inkling-2-Mini-UD-Q4_K_M (2stage-capped-think) + Qwen3-8B".into()),
    );
    root.insert(
        "model_sha256".into(),
        JsonValue::String(sha256_hex(b"cross-model-e4b")),
    );
    root.insert(
        "engine_name".into(),
        JsonValue::String("llama.cpp + swarm-cuda + pure-rust-egglog-v2".into()),
    );
    root.insert(
        "device_name".into(),
        JsonValue::String("NVIDIA GB10".into()),
    );
    root.insert("max_new_tokens".into(), JsonValue::Uint(704));
    root.insert(
        "arms".into(),
        JsonValue::Array(vec![
            make_arm(
                "arm_e4b_raw_inkling_nothink",
                raw_resps,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ),
            make_arm(
                "arm_e4b_qwen3_single_py",
                qwen_single_resps,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ),
            make_arm(
                "arm_e4b_egglog_nothink_pair",
                nothink_pair_resps,
                16,
                24,
                0,
                0,
                16,
                4,
                0,
                0,
                0,
            ),
            make_arm(
                "arm_e4b_egglog_capped_think_pair",
                capped_think_pair_resps,
                4,
                32,
                32,
                0,
                4,
                2,
                4,
                4,
                0,
            ),
        ]),
    );
    to_pretty_string(&JsonValue::Object(root)).into_bytes()
}

#[test]
fn v6_lockbox_is_zero_check_prompt_lint_clean_and_100pct_disjoint_from_v1_to_v5() {
    let v1 = generate_zero_chk_sym_lockbox(ZERO_CHK_SYM_LOCKBOX_ID).expect("generate v1");
    let v2 = generate_zero_chk_sym_lockbox(ZERO_CHK_SYM_LOCKBOX_ID_V2).expect("generate v2");
    let v3 = generate_zero_chk_sym_lockbox(ZERO_CHK_SYM_LOCKBOX_ID_V3).expect("generate v3");
    let v4 = generate_zero_chk_sym_lockbox(ZERO_CHK_SYM_LOCKBOX_ID_V4).expect("generate v4");
    let v5 = generate_zero_chk_sym_lockbox(ZERO_CHK_SYM_LOCKBOX_ID_V5).expect("generate v5");
    let v6 = generate_zero_chk_sym_lockbox(ZERO_CHK_SYM_LOCKBOX_ID_V6).expect("generate v6");

    assert_eq!(v6.manifest.lockbox_id, ZERO_CHK_SYM_LOCKBOX_ID_V6);
    assert_eq!(v6.manifest.cohort_count, COHORT_COUNT);
    assert_eq!(v6.manifest.episodes_per_cohort, EPISODES_PER_COHORT);
    assert_eq!(v6.manifest.total_episodes, TOTAL_EPISODES);
    assert_eq!(v6.manifest.public_checks_per_prompt, 0);
    for prior_seed in [
        v1.manifest.seed,
        v2.manifest.seed,
        v3.manifest.seed,
        v4.manifest.seed,
        v5.manifest.seed,
    ] {
        assert_ne!(v6.manifest.seed, prior_seed);
    }

    let f6: BTreeSet<&str> = ALL_FAMILIES_V6.into_iter().collect();
    for prior_fams in [
        ALL_FAMILIES,
        ALL_FAMILIES_V2,
        ALL_FAMILIES_V3,
        ALL_FAMILIES_V4,
        ALL_FAMILIES_V5,
    ] {
        let fp: BTreeSet<&str> = prior_fams.into_iter().collect();
        assert!(f6.is_disjoint(&fp));
    }
    assert!(f6.contains(FAMILY_V6_TIDAL_TURBINE));
    assert!(f6.contains(FAMILY_V6_BIOREACTOR_FEED));
    assert!(f6.contains(FAMILY_V6_PORT_CRANE));
    assert!(f6.contains(FAMILY_V6_QUANTUM_CRYO));

    let pub_v6_str = to_pretty_string(&v6.public_tasks_json);
    verify_zero_chk_sym_public_zero_leak(
        pub_v6_str.as_bytes(),
        Some(&v6.manifest),
        ParseLimits::default(),
    )
    .expect("v6 public tasks must pass zero-leak & zero-check");

    // Must pass environment-lab prompt_lint 32/32 clean!
    let lint_report =
        lint_lockbox_pack(pub_v6_str.as_bytes(), ParseLimits::default()).expect("lint v6");
    assert_eq!(lint_report.schema_version, PROMPT_LINT_REPORT_SCHEMA);
    assert!(
        lint_report.passed,
        "v6 must pass prompt_lint 32/32 clean: {:?}",
        lint_report.findings_by_code
    );
    assert_eq!(lint_report.clean_tasks, 32);
    assert_eq!(lint_report.flagged_tasks, 0);
    assert_eq!(lint_report.total_findings, 0);

    let mut prior_ids = BTreeSet::new();
    let mut prior_prompts = BTreeSet::new();
    for doc in [
        &v1.public_tasks_json,
        &v2.public_tasks_json,
        &v3.public_tasks_json,
        &v4.public_tasks_json,
        &v5.public_tasks_json,
    ] {
        for t in doc.req_field("tasks").unwrap().as_array().unwrap() {
            prior_ids.insert(t.req_field("task_id").unwrap().as_str().unwrap());
            prior_prompts.insert(t.req_field("prompt").unwrap().as_str().unwrap());
        }
    }

    let v6_tasks = v6
        .public_tasks_json
        .req_field("tasks")
        .unwrap()
        .as_array()
        .unwrap();
    assert_eq!(v6_tasks.len(), 32);
    let mut indented_2sp = 0usize;
    let mut indented_4sp = 0usize;
    for t in v6_tasks {
        let tid = t.req_field("task_id").unwrap().as_str().unwrap();
        let prompt = t.req_field("prompt").unwrap().as_str().unwrap();
        assert!(tid.starts_with("zchk_sym_v6_"));
        assert!(!prior_ids.contains(tid), "v6 task_id `{tid}` overlapped");
        assert!(!prior_prompts.contains(prompt), "v6 prompt overlapped");
        if prompt.contains("\n  - ") {
            indented_2sp += 1;
        }
        if prompt.contains("\n    - ") {
            indented_4sp += 1;
        }
    }
    assert_eq!(indented_2sp, 32);
    assert_eq!(indented_4sp, 16);

    assert!(eval_v6_tidal_turbine_governor(240, 205, 9, 118, 355, 170, 20, 44, 670) > 0);
    assert!(eval_v6_bioreactor_feed_controller(255, 215, 9, 125, 370, 176, 17, 50, 700) > 0);
    assert!(eval_v6_port_crane_berth_scheduler(135, 215, 10, 410, 72, 88, 375, 11, 92) > 0);
    assert!(eval_v6_quantum_cryocooler_balancer(145, 235, 10, 92, 108, 62, 5, 470) > 0);
}

#[test]
fn v6_cli_seal_export_lint_grade_tracks_syntactic_diff_and_refuses_second_replay_rc1() {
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
            ZERO_CHK_SYM_LOCKBOX_ID_V6,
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
    assert!(ledger_path.is_file());

    let lint = Command::new(bin)
        .args(["lint-prompts", "--population"])
        .arg(&pop_dir)
        .output()
        .expect("run lint-prompts");
    assert!(
        lint.status.success(),
        "lint-prompts failed on v6: {}",
        String::from_utf8_lossy(&lint.stderr)
    );
    let lint_json =
        environment_lab::json::parse_bounded_bytes(&lint.stdout, ParseLimits::default()).unwrap();
    assert_eq!(lint_json.req_field("passed").unwrap().as_bool(), Some(true));
    assert_eq!(
        lint_json.req_field("clean_tasks").unwrap().as_u64(),
        Some(32)
    );

    let exp = Command::new(bin)
        .arg("export-zero-chk-sym-tasks")
        .arg("--population-dir")
        .arg(&pop_dir)
        .arg("--out")
        .arg(&export_dir)
        .output()
        .expect("run export");
    assert!(exp.status.success());
    assert!(export_dir.join("COMPLETE").is_file());

    let sealed_bytes = fs::read(sealed_dir.join("sealed_contracts.json")).unwrap();
    let sealed =
        parse_zero_chk_sym_sealed_contracts(&sealed_bytes, ParseLimits::default()).unwrap();
    let sub_bytes = make_v6_four_arm_submission_bytes(&sealed, false);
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
    assert!(g1.status.success());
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
            a.req_field("arm_id").unwrap().as_str() == Some("arm_e4b_egglog_capped_think_pair")
        })
        .unwrap();
    assert_eq!(
        egg.req_field("formal_egraph_proofs").unwrap().as_u64(),
        Some(32)
    );
    assert_eq!(
        egg.req_field("formal_proofs_with_syntactic_diff")
            .unwrap()
            .as_u64(),
        Some(32)
    );
    assert_eq!(
        egg.req_field("egraph_caught_beyond_12_fuzz")
            .unwrap()
            .as_u64(),
        Some(2)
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
    let gen = generate_zero_chk_sym_lockbox(ZERO_CHK_SYM_LOCKBOX_ID_V6).unwrap();
    let bad_bytes = make_v6_four_arm_submission_bytes(&sealed, true);
    let bad_sub = parse_zero_chk_sym_submission(&bad_bytes, ParseLimits::default()).unwrap();
    let bad_res = grade_zero_chk_sym_submission(
        &gen.manifest,
        &sealed,
        &bad_sub,
        &sha256_hex(&bad_bytes),
        &gen.initial_ledger,
        "2026-11-29T02:30:00Z",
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

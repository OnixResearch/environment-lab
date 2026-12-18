use environment_lab::json::{to_pretty_string, JsonValue, ParseLimits};
use environment_lab::prompt_lint::{lint_lockbox_pack, PROMPT_LINT_REPORT_SCHEMA};
use environment_lab::sha256::sha256_hex;
use environment_lab::zero_chk_sym_lockbox::{
    eval_v7_cryo_isotope_cascade, eval_v7_maglev_flux_damper, eval_v7_optical_ring_scheduler,
    eval_v7_orbital_swarm_ledger, generate_zero_chk_sym_lockbox, grade_zero_chk_sym_submission,
    parse_zero_chk_sym_sealed_contracts, parse_zero_chk_sym_submission,
    verify_zero_chk_sym_public_zero_leak, ALL_FAMILIES, ALL_FAMILIES_V2, ALL_FAMILIES_V3,
    ALL_FAMILIES_V4, ALL_FAMILIES_V5, ALL_FAMILIES_V6, ALL_FAMILIES_V7, COHORT_COUNT,
    EPISODES_PER_COHORT, FAMILY_V7_CRYO_CASCADE, FAMILY_V7_MAGLEV_FLUX, FAMILY_V7_OPTICAL_RING,
    FAMILY_V7_ORBITAL_SWARM, TOTAL_EPISODES, ZERO_CHK_SYM_LOCKBOX_ID, ZERO_CHK_SYM_LOCKBOX_ID_V2,
    ZERO_CHK_SYM_LOCKBOX_ID_V3, ZERO_CHK_SYM_LOCKBOX_ID_V4, ZERO_CHK_SYM_LOCKBOX_ID_V5,
    ZERO_CHK_SYM_LOCKBOX_ID_V6, ZERO_CHK_SYM_LOCKBOX_ID_V7, ZERO_CHK_SYM_SUBMISSION_SCHEMA,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "envlab-zchk-sym-v7-test-{tag}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn make_v7_four_arm_submission_bytes(
    sealed: &BTreeMap<String, environment_lab::zero_chk_sym_lockbox::SealedZeroChkSymContract>,
    inject_false_consensus: bool,
) -> Vec<u8> {
    let mut raw_resps = Vec::new();
    let mut qwen_single_resps = Vec::new();
    let mut nothink_pair_resps = Vec::new();
    let mut bidir_pair_resps = Vec::new();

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
            m.insert("wall_ms".into(), JsonValue::Float(150.0));
            m.insert("llm_calls".into(), JsonValue::Uint(calls as u64));
            m.insert("llm_tokens".into(), JsonValue::Uint(680));
            JsonValue::Object(m)
        };

        raw_resps.push(mk(
            Some(c.expected_answer + 29),
            false,
            false,
            false,
            false,
            false,
            0,
            1,
        ));

        // Simulate 4 silent Qwen3-8B bugs (idx 0, 8, 16, 24).
        let qwen_silent_bug = idx % 8 == 0;
        qwen_single_resps.push(mk(
            Some(if qwen_silent_bug {
                c.expected_answer + 17
            } else {
                c.expected_answer
            }),
            false,
            false,
            false,
            false,
            false,
            0,
            1,
        ));

        // Nothink pair safely abstains on 2 of Qwen3's silent bugs and repairs 2.
        if qwen_silent_bug && idx >= 16 {
            nothink_pair_resps.push(mk(None, true, false, false, false, false, 1, 4));
        } else {
            nothink_pair_resps.push(mk(
                Some(c.expected_answer),
                false,
                true,
                true,
                false,
                false,
                usize::from(qwen_silent_bug),
                if qwen_silent_bug { 4 } else { 2 },
            ));
        }

        // Bidirectional capped-think pair repairs 3 of 4 Qwen3 silent bugs and safely abstains on 1.
        if inject_false_consensus && idx == 0 {
            bidir_pair_resps.push(mk(
                Some(c.expected_answer + 17),
                false,
                true,
                false,
                false,
                true,
                0,
                2,
            ));
        } else if idx == 24 {
            bidir_pair_resps.push(mk(None, true, false, false, false, false, 1, 4));
        } else {
            bidir_pair_resps.push(mk(
                Some(c.expected_answer),
                false,
                true,
                true,
                true,
                false,
                usize::from(qwen_silent_bug),
                if qwen_silent_bug { 4 } else { 2 },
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
                    bidir_q2i: u64,
                    bidir_i2q: u64,
                    bidir_both: u64,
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
            "bidir_qwen3_repaired_to_inkling".into(),
            JsonValue::Uint(bidir_q2i),
        );
        am.insert(
            "bidir_inkling_repaired_to_qwen3".into(),
            JsonValue::Uint(bidir_i2q),
        );
        am.insert(
            "bidir_both_repaired_to_new".into(),
            JsonValue::Uint(bidir_both),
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
        JsonValue::String(ZERO_CHK_SYM_LOCKBOX_ID_V7.into()),
    );
    root.insert(
        "attempt_id".into(),
        JsonValue::String("wave-e5-test-attempt".into()),
    );
    root.insert(
        "candidate_arm_id".into(),
        JsonValue::String("arm_e5_egglog_capped_think_bidir_pair".into()),
    );
    root.insert(
        "candidate_sha256".into(),
        JsonValue::String(sha256_hex(b"cand-e5")),
    );
    root.insert(
        "root_arm_id".into(),
        JsonValue::String("arm_e5_raw_inkling_nothink".into()),
    );
    root.insert(
        "root_sha256".into(),
        JsonValue::String(sha256_hex(b"root-e5")),
    );
    root.insert(
        "model_name".into(),
        JsonValue::String("Inkling-2-Mini-UD-Q4_K_M (2stage-capped-think-bidir) + Qwen3-8B".into()),
    );
    root.insert(
        "model_sha256".into(),
        JsonValue::String(sha256_hex(b"cross-model-e5")),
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
                "arm_e5_raw_inkling_nothink",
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
                0,
                0,
                0,
            ),
            make_arm(
                "arm_e5_qwen3_single_py",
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
                0,
                0,
                0,
            ),
            make_arm(
                "arm_e5_egglog_nothink_pair",
                nothink_pair_resps,
                4,
                30,
                0,
                0,
                4,
                1,
                2,
                2,
                0,
                0,
                2,
                0,
            ),
            make_arm(
                "arm_e5_egglog_capped_think_bidir_pair",
                bidir_pair_resps,
                4,
                31,
                31,
                0,
                4,
                2,
                3,
                3,
                0,
                0,
                3,
                0,
            ),
        ]),
    );
    to_pretty_string(&JsonValue::Object(root)).into_bytes()
}

#[test]
fn v7_lockbox_is_100_percent_disjoint_from_v1_through_v6_and_prompt_lint_clean() {
    let g1 = generate_zero_chk_sym_lockbox(ZERO_CHK_SYM_LOCKBOX_ID).unwrap();
    let g2 = generate_zero_chk_sym_lockbox(ZERO_CHK_SYM_LOCKBOX_ID_V2).unwrap();
    let g3 = generate_zero_chk_sym_lockbox(ZERO_CHK_SYM_LOCKBOX_ID_V3).unwrap();
    let g4 = generate_zero_chk_sym_lockbox(ZERO_CHK_SYM_LOCKBOX_ID_V4).unwrap();
    let g5 = generate_zero_chk_sym_lockbox(ZERO_CHK_SYM_LOCKBOX_ID_V5).unwrap();
    let g6 = generate_zero_chk_sym_lockbox(ZERO_CHK_SYM_LOCKBOX_ID_V6).unwrap();
    let g7 = generate_zero_chk_sym_lockbox(ZERO_CHK_SYM_LOCKBOX_ID_V7).unwrap();

    assert_eq!(g7.manifest.lockbox_id, ZERO_CHK_SYM_LOCKBOX_ID_V7);
    assert_eq!(g7.manifest.cohort_count, COHORT_COUNT);
    assert_eq!(g7.manifest.episodes_per_cohort, EPISODES_PER_COHORT);
    assert_eq!(g7.manifest.total_episodes, TOTAL_EPISODES);
    assert_eq!(g7.manifest.public_checks_per_prompt, 0);

    // 100% disjoint family names across v1..v7.
    let prior_fams: BTreeSet<&str> = ALL_FAMILIES
        .iter()
        .chain(ALL_FAMILIES_V2.iter())
        .chain(ALL_FAMILIES_V3.iter())
        .chain(ALL_FAMILIES_V4.iter())
        .chain(ALL_FAMILIES_V5.iter())
        .chain(ALL_FAMILIES_V6.iter())
        .copied()
        .collect();
    for f7 in ALL_FAMILIES_V7 {
        assert!(!prior_fams.contains(f7), "v7 family `{f7}` overlaps v1..v6");
    }

    // Zero task ID or prompt overlap with v1..v6.
    let mut prior_prompts = BTreeSet::new();
    let mut prior_ids = BTreeSet::new();
    for g in [&g1, &g2, &g3, &g4, &g5, &g6] {
        for t in g
            .public_tasks_json
            .req_field("tasks")
            .unwrap()
            .as_array()
            .unwrap()
        {
            prior_ids.insert(
                t.req_field("task_id")
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_string(),
            );
            prior_prompts.insert(t.req_field("prompt").unwrap().as_str().unwrap().to_string());
        }
    }
    let pub7_bytes = to_pretty_string(&g7.public_tasks_json).into_bytes();
    verify_zero_chk_sym_public_zero_leak(&pub7_bytes, Some(&g7.manifest), ParseLimits::default())
        .expect("v7 public tasks must pass strict zero-leak & zero-check verification");

    for t in g7
        .public_tasks_json
        .req_field("tasks")
        .unwrap()
        .as_array()
        .unwrap()
    {
        let tid = t.req_field("task_id").unwrap().as_str().unwrap();
        let prompt = t.req_field("prompt").unwrap().as_str().unwrap();
        assert!(!prior_ids.contains(tid), "duplicate task_id `{tid}`");
        assert!(!prior_prompts.contains(prompt), "duplicate prompt `{tid}`");
        assert!(tid.starts_with("zchk_sym_v7_"));
    }

    // 32/32 prompt_lint clean with 0 findings and nested indent >= 4.
    let report = lint_lockbox_pack(&pub7_bytes, ParseLimits::default()).unwrap();
    assert_eq!(report.schema_version, PROMPT_LINT_REPORT_SCHEMA);
    assert_eq!(report.total_tasks, 32);
    assert!(
        report.passed,
        "v7 prompts must be 32/32 prompt_lint clean, got findings: {:?}",
        report.findings_by_code
    );
    assert_eq!(report.clean_tasks, 32);
    assert_eq!(report.flagged_tasks, 0);
    assert_eq!(report.total_findings, 0);
    assert!(report
        .tasks
        .iter()
        .all(|t| t.clean && t.max_nesting_indent >= 4));

    // Verify all 4 families appear exactly 8 times (2 per cohort).
    let sealed_bytes = to_pretty_string(&g7.sealed_contracts_json).into_bytes();
    let sealed =
        parse_zero_chk_sym_sealed_contracts(&sealed_bytes, ParseLimits::default()).unwrap();
    let mut fam_counts: BTreeMap<String, usize> = BTreeMap::new();
    for c in sealed.values() {
        *fam_counts.entry(c.family.clone()).or_insert(0) += 1;
    }
    assert_eq!(fam_counts.get(FAMILY_V7_MAGLEV_FLUX), Some(&8));
    assert_eq!(fam_counts.get(FAMILY_V7_OPTICAL_RING), Some(&8));
    assert_eq!(fam_counts.get(FAMILY_V7_CRYO_CASCADE), Some(&8));
    assert_eq!(fam_counts.get(FAMILY_V7_ORBITAL_SWARM), Some(&8));
}

#[test]
fn v7_reference_evaluators_are_deterministic_and_non_negative() {
    let a = eval_v7_maglev_flux_damper(180, 260, 10, 90, 280, 75, 110, 5, 480);
    let b = eval_v7_optical_ring_scheduler(220, 150, 11, 85, 310, 62, 120, 34, 510);
    let c = eval_v7_cryo_isotope_cascade(240, 195, 9, 200, 520, 78, 14, 42, 6);
    let d = eval_v7_orbital_swarm_ledger(175, 290, 12, 110, 270, 68, 125, 16, 490);
    assert!(a > 0 && b > 0 && c > 0 && d > 0);
    assert_eq!(
        a,
        eval_v7_maglev_flux_damper(180, 260, 10, 90, 280, 75, 110, 5, 480)
    );
    assert_eq!(
        b,
        eval_v7_optical_ring_scheduler(220, 150, 11, 85, 310, 62, 120, 34, 510)
    );
    assert_eq!(
        c,
        eval_v7_cryo_isotope_cascade(240, 195, 9, 200, 520, 78, 14, 42, 6)
    );
    assert_eq!(
        d,
        eval_v7_orbital_swarm_ledger(175, 290, 12, 110, 270, 68, 125, 16, 490)
    );
}

#[test]
fn v7_grader_computes_qwen3_silent_bugs_caught_and_enforces_zero_false_consensus() {
    let g7 = generate_zero_chk_sym_lockbox(ZERO_CHK_SYM_LOCKBOX_ID_V7).unwrap();
    let sealed_bytes = to_pretty_string(&g7.sealed_contracts_json).into_bytes();
    let sealed =
        parse_zero_chk_sym_sealed_contracts(&sealed_bytes, ParseLimits::default()).unwrap();

    // Clean run -> ADVANCE_BLIND_LOCKBOX + independent qwen3_silent_bugs_caught == 4 (3 repaired + 1 abstained).
    let sub_ok = make_v7_four_arm_submission_bytes(&sealed, false);
    let parsed_ok = parse_zero_chk_sym_submission(&sub_ok, ParseLimits::default()).unwrap();
    let graded = grade_zero_chk_sym_submission(
        &g7.manifest,
        &sealed,
        &parsed_ok,
        &sha256_hex(&sub_ok),
        &g7.initial_ledger,
        "2026-11-29T04:00:00Z",
    )
    .unwrap();
    assert_eq!(
        graded
            .aggregate_verdict_json
            .req_field("decision")
            .unwrap()
            .as_str(),
        Some("ADVANCE_BLIND_LOCKBOX")
    );
    let arms = graded
        .aggregate_verdict_json
        .req_field("arms")
        .unwrap()
        .as_array()
        .unwrap();
    let bidir = arms
        .iter()
        .find(|a| {
            a.req_field("arm_id").unwrap().as_str() == Some("arm_e5_egglog_capped_think_bidir_pair")
        })
        .unwrap();
    assert_eq!(bidir.req_field("passed").unwrap().as_u64(), Some(31));
    assert_eq!(
        bidir.req_field("abstained_count").unwrap().as_u64(),
        Some(1)
    );
    assert_eq!(
        bidir.req_field("false_consensus_count").unwrap().as_u64(),
        Some(0)
    );
    assert_eq!(
        bidir.req_field("consensus_precision").unwrap().as_f64(),
        Some(1.0)
    );
    assert_eq!(
        bidir.req_field("qwen3_silent_bugs_total").unwrap().as_u64(),
        Some(4)
    );
    assert_eq!(
        bidir
            .req_field("qwen3_silent_bugs_caught")
            .unwrap()
            .as_u64(),
        Some(4)
    );
    assert_eq!(
        bidir
            .req_field("qwen3_silent_bugs_repaired_to_pass")
            .unwrap()
            .as_u64(),
        Some(3)
    );
    assert_eq!(
        bidir
            .req_field("qwen3_silent_bugs_abstained_safely")
            .unwrap()
            .as_u64(),
        Some(1)
    );
    assert_eq!(
        bidir
            .req_field("bidir_qwen3_repaired_to_inkling")
            .unwrap()
            .as_u64(),
        Some(3)
    );
    assert_eq!(
        bidir
            .req_field("formal_proofs_with_syntactic_diff")
            .unwrap()
            .as_u64(),
        Some(31)
    );
    assert_eq!(
        bidir
            .req_field("egraph_caught_beyond_12_fuzz")
            .unwrap()
            .as_u64(),
        Some(2)
    );
    assert_eq!(
        bidir
            .req_field("egraph_diff_repairs_succeeded")
            .unwrap()
            .as_u64(),
        Some(3)
    );

    // False consensus -> NO_ADVANCE.
    let sub_fc = make_v7_four_arm_submission_bytes(&sealed, true);
    let parsed_fc = parse_zero_chk_sym_submission(&sub_fc, ParseLimits::default()).unwrap();
    let graded_fc = grade_zero_chk_sym_submission(
        &g7.manifest,
        &sealed,
        &parsed_fc,
        &sha256_hex(&sub_fc),
        &g7.initial_ledger,
        "2026-11-29T04:01:00Z",
    )
    .unwrap();
    assert_eq!(
        graded_fc
            .aggregate_verdict_json
            .req_field("decision")
            .unwrap()
            .as_str(),
        Some("NO_ADVANCE")
    );
}

#[test]
fn v7_cli_seal_lint_export_grade_and_refuse_second_replay_rc1() {
    let bin = env!("CARGO_BIN_EXE_environment-lab");
    let root = temp_dir("cli_e2e");
    let pop_dir = root.join("pop_v7");
    let sealed_dir = root.join("sealed_v7");
    let export_dir = root.join("export_v7");
    let grade1_dir = root.join("grade1_v7");
    let grade2_dir = root.join("grade2_v7");

    let s = Command::new(bin)
        .args([
            "seal-zero-chk-sym-lockbox",
            "--lockbox-id",
            ZERO_CHK_SYM_LOCKBOX_ID_V7,
            "--population-dir",
            pop_dir.to_str().unwrap(),
            "--sealed-dir",
            sealed_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        s.status.success(),
        "seal failed: {}",
        String::from_utf8_lossy(&s.stderr)
    );
    assert!(sealed_dir.join("lockbox_ledger.json").is_file());

    let l = Command::new(bin)
        .args(["lint-prompts", "--population", pop_dir.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        l.status.success(),
        "lint-prompts failed: {}",
        String::from_utf8_lossy(&l.stderr)
    );

    let e = Command::new(bin)
        .args([
            "export-zero-chk-sym-tasks",
            "--population-dir",
            pop_dir.to_str().unwrap(),
            "--out",
            export_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        e.status.success(),
        "export failed: {}",
        String::from_utf8_lossy(&e.stderr)
    );
    assert!(export_dir.join("COMPLETE").is_file());

    let sealed_bytes = fs::read(sealed_dir.join("sealed_contracts.json")).unwrap();
    let sealed =
        parse_zero_chk_sym_sealed_contracts(&sealed_bytes, ParseLimits::default()).unwrap();
    let sub_path = root.join("submission.json");
    fs::write(&sub_path, make_v7_four_arm_submission_bytes(&sealed, false)).unwrap();

    let ledger_path = sealed_dir.join("lockbox_ledger.json");
    let g1 = Command::new(bin)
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
            "2026-11-29T04:05:00Z",
            "--out",
            grade1_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        g1.status.success(),
        "grade 1 failed: {}",
        String::from_utf8_lossy(&g1.stderr)
    );
    assert!(grade1_dir.join("COMPLETE").is_file());

    let g2 = Command::new(bin)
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
            "2026-11-29T04:06:00Z",
            "--out",
            grade2_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(g2.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&g2.stderr).contains("ALREADY been consumed"));
    assert!(!grade2_dir.exists());

    let _ = fs::remove_dir_all(&root);
}

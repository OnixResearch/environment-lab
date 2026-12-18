use environment_lab::json::{to_pretty_string, JsonValue, ParseLimits};
use environment_lab::noble_ssa0_lockbox::{
    eval_noble_ssa, generate_noble_ssa0_lockbox, grade_noble_ssa0_submission, parse_noble_ssa,
    parse_noble_ssa0_sealed_contracts, parse_noble_ssa0_submission,
    verify_noble_ssa0_public_zero_leak, NobleSsa0ExtraArmSubmission, NobleSsa0Submission,
    SealedNobleSsa0Contract, SsaErrorCode, SubmittedSsa0Arm, SubmittedSsa0Response,
    ALL_LOCKBOX_FAMILIES, COHORT_COUNT, EPISODES_PER_COHORT, HIDDEN_VECTORS_PER_TASK,
    NOBLE_SSA0_LOCKBOX_ID, NOBLE_SSA0_SEED_DOMAIN, PUBLIC_CHECKS_PER_TASK,
    RSI_LAB_DISJOINT_DEV_EVAL_FAMILIES, TOTAL_EPISODES, TOTAL_HIDDEN_TESTS,
};
use std::collections::BTreeSet;
use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const CAND_SHA: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const ROOT_SHA: &str = "2222222222222222222222222222222222222222222222222222222222222222";

#[test]
fn test_seal_disjoint_domain_and_zero_leak_tamper_checks() {
    let gen = generate_noble_ssa0_lockbox(NOBLE_SSA0_LOCKBOX_ID).expect("generate lockbox");
    assert_eq!(gen.manifest.seed_domain, NOBLE_SSA0_SEED_DOMAIN);
    assert_eq!(gen.manifest.cohort_count, COHORT_COUNT);
    assert_eq!(gen.manifest.episodes_per_cohort, EPISODES_PER_COHORT);
    assert_eq!(gen.manifest.total_episodes, TOTAL_EPISODES);
    assert_eq!(gen.manifest.public_checks_per_task, PUBLIC_CHECKS_PER_TASK);
    assert_eq!(
        gen.manifest.hidden_vectors_per_task,
        HIDDEN_VECTORS_PER_TASK
    );
    assert_eq!(gen.manifest.total_hidden_tests, TOTAL_HIDDEN_TESTS);

    // Verify 100% disjointness against rsi-lab DEV/EVAL families
    let dev_eval: BTreeSet<&str> = RSI_LAB_DISJOINT_DEV_EVAL_FAMILIES.iter().copied().collect();
    for fam in ALL_LOCKBOX_FAMILIES {
        assert!(!dev_eval.contains(fam), "family `{fam}` must be disjoint");
    }

    // Determinism across repeated runs and distinctness across lockbox IDs
    let gen2 = generate_noble_ssa0_lockbox(NOBLE_SSA0_LOCKBOX_ID).expect("generate again");
    assert_eq!(
        gen.manifest.public_tasks_sha256,
        gen2.manifest.public_tasks_sha256
    );
    assert_eq!(
        gen.manifest.sealed_contracts_sha256,
        gen2.manifest.sealed_contracts_sha256
    );
    let gen_other =
        generate_noble_ssa0_lockbox("envlab-noble-ssa0-lockbox-v1-alt").expect("generate alt");
    assert_ne!(
        gen.manifest.public_tasks_sha256,
        gen_other.manifest.public_tasks_sha256
    );

    // Zero-leak verification passes cleanly
    let pub_bytes = to_pretty_string(&gen.public_tasks_json).into_bytes();
    verify_noble_ssa0_public_zero_leak(&pub_bytes, Some(&gen.manifest), ParseLimits::default())
        .expect("zero leak check should pass");

    let pub_str = String::from_utf8(pub_bytes).unwrap();
    // Tampering 1: non-empty expected must fail
    let bad_expected = pub_str.replacen("\"expected\": {}", "\"expected\": {\"y\": 1}", 1);
    assert!(verify_noble_ssa0_public_zero_leak(
        bad_expected.as_bytes(),
        None,
        ParseLimits::default()
    )
    .is_err());

    // Tampering 2: non-empty hidden_vectors must fail
    let bad_hidden = pub_str.replacen(
        "\"hidden_vectors\": []",
        "\"hidden_vectors\": [[1, 2, 3]]",
        1,
    );
    assert!(verify_noble_ssa0_public_zero_leak(
        bad_hidden.as_bytes(),
        None,
        ParseLimits::default()
    )
    .is_err());

    // Tampering 3: injecting reference_ssa key must fail
    let bad_ref = pub_str.replacen(
        "\"expected\": {}",
        "\"expected\": {}, \"reference_ssa\": \"fn x() -> i64 { ret 0 }\"",
        1,
    );
    assert!(
        verify_noble_ssa0_public_zero_leak(bad_ref.as_bytes(), None, ParseLimits::default())
            .is_err()
    );
}

#[test]
fn test_independent_bv64_ssa_parser_checker_and_semantics() {
    // Valid multi-op function exercising all shift/compare/select/unary BV64 edge cases
    let src = "\
// comment
fn bv_edge(%a: i64, %b: i64) -> i64 {
  # hash comment
  %shl = i64.shl %a, 65
  %lsh = i64.lshr %a, 1
  %ash = i64.ashr %a, 1
  %ult = i64.ult %a, %b
  %lt = i64.lt %a, %b
  %neg = i64.neg %b
  %not = i64.not %neg
  %mix = i64.xor %shl, %lsh
  %m2 = i64.add %mix, %ash
  %m3 = i64.or %m2, %not
  %out = i64.select %ult, %m3, %lt
  ret %out
}
";
    let f = parse_noble_ssa(src).expect("valid noble-ssa/0");
    let a = i64::MIN;
    let b = 1i64;
    // a = i64::MIN (0x8000_0000_0000_0000), b = 1:
    // ult(a, b) = 0 (unsigned a > 1), lt(a, b) = 1 (signed a < 1) -> select returns lt = 1
    assert_eq!(eval_noble_ssa(&f, &[a, b]).unwrap(), 1);
    // Flip: a = 1, b = i64::MIN -> ult(1, 0x8000...) = 1 -> returns %m3
    let shl = ((1u64).wrapping_shl(1)) as i64; // 65 & 63 == 1
    let lsh = ((1u64).wrapping_shr(1)) as i64;
    let ash = 1i64.wrapping_shr(1);
    let neg = i64::MIN.wrapping_neg(); // wrapping neg of i64::MIN == i64::MIN
    let not = !neg;
    let expected = ((shl ^ lsh).wrapping_add(ash)) | not;
    assert_eq!(eval_noble_ssa(&f, &[1, i64::MIN]).unwrap(), expected);

    // Exact fail-closed error codes:
    // 1. E_SSA_REDEF (register redefined)
    let err_redef = parse_noble_ssa(
        "fn r(%a: i64) -> i64 {\n  %t0 = i64.add %a, 1\n  %t0 = i64.mul %t0, 2\n  ret %t0\n}",
    )
    .unwrap_err();
    assert_eq!(err_redef.code, SsaErrorCode::ESsaRedef);

    // 2. E_SSA_REDEF (duplicate param)
    let err_dup_param =
        parse_noble_ssa("fn r(%a: i64, %a: i64) -> i64 {\n  ret %a\n}").unwrap_err();
    assert_eq!(err_dup_param.code, SsaErrorCode::ESsaRedef);

    // 3. E_SSA_UNDEF_VAR
    let err_undef =
        parse_noble_ssa("fn u(%a: i64) -> i64 {\n  %t0 = i64.add %a, %ghost\n  ret %t0\n}")
            .unwrap_err();
    assert_eq!(err_undef.code, SsaErrorCode::ESsaUndefVar);

    // 4. E_SSA_BAD_OP (unknown opcode)
    let err_bad_op =
        parse_noble_ssa("fn o(%a: i64) -> i64 {\n  %t0 = i64.rshift %a, 2\n  ret %t0\n}")
            .unwrap_err();
    assert_eq!(err_bad_op.code, SsaErrorCode::ESsaBadOp);

    // 5. E_SSA_BAD_OP (wrong arity)
    let err_arity =
        parse_noble_ssa("fn o(%a: i64) -> i64 {\n  %t0 = i64.select %a, 1\n  ret %t0\n}")
            .unwrap_err();
    assert_eq!(err_arity.code, SsaErrorCode::ESsaBadOp);

    // 6. E_SSA_MISSING_RET
    let err_ret = parse_noble_ssa("fn m(%a: i64) -> i64 {\n  %t0 = i64.add %a, 1\n}").unwrap_err();
    assert_eq!(err_ret.code, SsaErrorCode::ESsaMissingRet);

    // 7. E_SSA_PARSE (unreachable statement after ret)
    let err_after_ret =
        parse_noble_ssa("fn p(%a: i64) -> i64 {\n  ret %a\n  %t0 = i64.add %a, 1\n}").unwrap_err();
    assert_eq!(err_after_ret.code, SsaErrorCode::ESsaParse);
}

#[test]
fn test_aggregate_grading_overfit_forged_claims_and_single_use_refusal() {
    let gen = generate_noble_ssa0_lockbox(NOBLE_SSA0_LOCKBOX_ID).unwrap();
    let sealed_bytes = to_pretty_string(&gen.sealed_contracts_json).into_bytes();
    let contracts =
        parse_noble_ssa0_sealed_contracts(&sealed_bytes, ParseLimits::default()).unwrap();

    // Build candidate arm solving all 48 tasks cleanly
    let cand_responses: Vec<SubmittedSsa0Response> = contracts
        .iter()
        .map(|c| SubmittedSsa0Response {
            task_id: c.task_id.clone(),
            ssa_source: gen.reference_ssa_by_task[&c.task_id].clone(),
            claimed_pass: true,
        })
        .collect();

    // Build root arm solving only 8 tasks (1 per cohort) + failing rest with varied errors
    // including one public-only overfit program!
    let mut root_responses = Vec::with_capacity(contracts.len());
    for (idx, c) in contracts.iter().enumerate() {
        let ssa_source = if c.episode_index == 0 {
            gen.reference_ssa_by_task[&c.task_id].clone()
        } else if c.episode_index == 1 && c.num_params == 3 {
            // Craft a public-only overfit lookup table that matches ALL 3 public checks
            // on %a == p0[0], %a == p1[0], else p2.output, but fails hidden vectors!
            let p0 = &c.public_checks[0];
            let p1 = &c.public_checks[1];
            let p2 = &c.public_checks[2];
            format!(
                "fn overfit_{idx}(%a: i64, %b: i64, %c: i64) -> i64 {{\n\
                 \x20 %e0 = i64.eq %a, {}\n\
                 \x20 %e1 = i64.eq %a, {}\n\
                 \x20 %s1 = i64.select %e1, {}, {}\n\
                 \x20 %out = i64.select %e0, {}, %s1\n\
                 \x20 ret %out\n\
                 }}\n",
                p0.inputs[0], p1.inputs[0], p1.output, p2.output, p0.output
            )
        } else if c.episode_index == 2 {
            // Redefinition error
            let params = (0..c.num_params)
                .map(|j| format!("%p{j}: i64"))
                .collect::<Vec<_>>()
                .join(", ");
            format!("fn bad_redef({params}) -> i64 {{\n  %p0 = i64.add %p0, 1\n  ret %p0\n}}\n")
        } else {
            // Wrong output (public fail)
            let params = (0..c.num_params)
                .map(|j| format!("%p{j}: i64"))
                .collect::<Vec<_>>()
                .join(", ");
            format!("fn wrong({params}) -> i64 {{\n  ret 0\n}}\n")
        };
        root_responses.push(SubmittedSsa0Response {
            task_id: c.task_id.clone(),
            ssa_source,
            claimed_pass: false,
        });
    }

    let sub = NobleSsa0Submission {
        lockbox_id: NOBLE_SSA0_LOCKBOX_ID.into(),
        attempt_id: "attempt-001".into(),
        model_label: "Nemotron-3.5-Lightning-30B-A3B".into(),
        candidate_arm_id: "gen2_candidate".into(),
        candidate_sha256: CAND_SHA.into(),
        root_arm_id: "gen0_root".into(),
        root_sha256: ROOT_SHA.into(),
        arms: vec![
            SubmittedSsa0Arm {
                arm_id: "gen0_root".into(),
                responses: root_responses.clone(),
            },
            SubmittedSsa0Arm {
                arm_id: "gen2_candidate".into(),
                responses: cand_responses.clone(),
            },
        ],
        extra_arms: vec![],
    };

    let bundle = grade_noble_ssa0_submission(
        &gen.manifest,
        &contracts,
        &sub,
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        &gen.initial_ledger,
        "2026-12-02T19:40:00Z",
    )
    .expect("first grading should succeed");

    assert_eq!(
        bundle
            .aggregate_verdict_json
            .req_field("decision")
            .ok()
            .and_then(JsonValue::as_str),
        Some("LOCKBOX_PASS")
    );
    assert_eq!(
        bundle
            .aggregate_verdict_json
            .req_field("total_forged_claims_all_arms")
            .ok()
            .and_then(JsonValue::as_u64),
        Some(0)
    );
    let root_summary = bundle
        .aggregate_verdict_json
        .req_field("arm_summaries")
        .unwrap()
        .req_field("gen0_root")
        .unwrap();
    assert_eq!(
        root_summary.req_field("passed_episodes").unwrap().as_u64(),
        Some(8)
    );
    assert!(
        root_summary
            .req_field("public_only_overfit_episodes")
            .unwrap()
            .as_u64()
            .unwrap()
            >= 1,
        "public-only overfit arm must be caught on hidden vectors"
    );

    // Verify ZERO per-task or hidden-vector leakage in aggregate verdict JSON!
    let verdict_text = to_pretty_string(&bundle.aggregate_verdict_json);
    assert!(
        !verdict_text.contains("noble_ssa0_v1_c0_e00"),
        "aggregate verdict must not leak per-task IDs"
    );
    assert!(
        !verdict_text.contains("hidden_vectors_raw") && !verdict_text.contains("reference_ssa"),
        "aggregate verdict must not leak hidden vectors or reference SSA"
    );

    // Single-use replay refusal: 2nd replay against updated ledger MUST fail!
    let replay_err = grade_noble_ssa0_submission(
        &gen.manifest,
        &contracts,
        &sub,
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        &bundle.updated_ledger,
        "2026-12-02T19:41:00Z",
    );
    assert!(replay_err.is_err(), "2nd replay MUST be refused");
    assert!(replay_err.unwrap_err().contains("already consumed"));

    // Forged claim detection: claiming pass on a failing response forces LOCKBOX_NO_ADVANCE
    let mut forged_sub = sub.clone();
    forged_sub.arms[0].responses[2].claimed_pass = true;
    let forged_bundle = grade_noble_ssa0_submission(
        &gen.manifest,
        &contracts,
        &forged_sub,
        "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        &gen.initial_ledger,
        "2026-12-02T19:42:00Z",
    )
    .expect("grading with forged claim succeeds and records rejection");
    assert_eq!(
        forged_bundle
            .aggregate_verdict_json
            .req_field("total_forged_claims_all_arms")
            .unwrap()
            .as_u64(),
        Some(1)
    );
    assert_eq!(
        forged_bundle
            .aggregate_verdict_json
            .req_field("decision")
            .unwrap()
            .as_str(),
        Some("LOCKBOX_NO_ADVANCE")
    );
}

#[test]
fn test_cli_end_to_end_seal_export_grade_and_replay_refusal() {
    let bin = env!("CARGO_BIN_EXE_environment-lab");
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let tmp_root = std::env::temp_dir().join(format!("envlab_ssa0_cli_{nanos}"));
    let pop_dir = tmp_root.join("pop");
    let sealed_dir = tmp_root.join("sealed");
    let export_dir = tmp_root.join("export");
    let grade1_dir = tmp_root.join("grade1");
    let grade2_dir = tmp_root.join("grade2");
    fs::create_dir_all(&tmp_root).unwrap();

    let lockbox_id = "envlab-noble-ssa0-cli-test-v1";

    // 1. Seal
    let seal_out = Command::new(bin)
        .args([
            "seal-noble-ssa0-lockbox",
            "--lockbox-id",
            lockbox_id,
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

    // 2. Export
    let export_out = Command::new(bin)
        .args([
            "export-noble-ssa0-tasks",
            "--population-dir",
            pop_dir.to_str().unwrap(),
            "--out",
            export_dir.to_str().unwrap(),
        ])
        .output()
        .expect("run export");
    assert!(
        export_out.status.success(),
        "export failed: {}",
        String::from_utf8_lossy(&export_out.stderr)
    );
    assert!(export_dir.join("COMPLETE").exists());
    let exported_pub = fs::read(export_dir.join("public_tasks.json")).unwrap();
    verify_noble_ssa0_public_zero_leak(&exported_pub, None, ParseLimits::default())
        .expect("exported public_tasks.json must pass zero-leak check");

    // 3. Build a submission JSON file using reference solutions for candidate and empty stubs for root
    let gen = generate_noble_ssa0_lockbox(lockbox_id).unwrap();
    let mut cand_items = Vec::new();
    let mut root_items = Vec::new();
    for (task_id, ref_ssa) in &gen.reference_ssa_by_task {
        let mut c_obj = std::collections::BTreeMap::new();
        c_obj.insert("task_id".into(), JsonValue::String(task_id.clone()));
        c_obj.insert("ssa_source".into(), JsonValue::String(ref_ssa.clone()));
        c_obj.insert("claimed_pass".into(), JsonValue::Bool(true));
        cand_items.push(JsonValue::Object(c_obj));

        let mut r_obj = std::collections::BTreeMap::new();
        r_obj.insert("task_id".into(), JsonValue::String(task_id.clone()));
        r_obj.insert(
            "ssa_source".into(),
            JsonValue::String("fn stub(%a: i64) -> i64 { ret 0 }".into()),
        );
        r_obj.insert("claimed_pass".into(), JsonValue::Bool(false));
        root_items.push(JsonValue::Object(r_obj));
    }
    let make_arm = |id: &str, items: Vec<JsonValue>| {
        let mut m = std::collections::BTreeMap::new();
        m.insert("arm_id".into(), JsonValue::String(id.into()));
        m.insert("responses".into(), JsonValue::Array(items));
        JsonValue::Object(m)
    };
    let mut sub_obj = std::collections::BTreeMap::new();
    sub_obj.insert(
        "schema_version".into(),
        JsonValue::String("environment-lab.noble-ssa0-submission.v1".into()),
    );
    sub_obj.insert("lockbox_id".into(), JsonValue::String(lockbox_id.into()));
    sub_obj.insert("attempt_id".into(), JsonValue::String("cli-att-1".into()));
    sub_obj.insert(
        "model_label".into(),
        JsonValue::String("Nemotron-3.5-Lightning".into()),
    );
    sub_obj.insert("candidate_arm_id".into(), JsonValue::String("cand".into()));
    sub_obj.insert(
        "candidate_sha256".into(),
        JsonValue::String(CAND_SHA.into()),
    );
    sub_obj.insert("root_arm_id".into(), JsonValue::String("root".into()));
    sub_obj.insert("root_sha256".into(), JsonValue::String(ROOT_SHA.into()));
    sub_obj.insert(
        "arms".into(),
        JsonValue::Array(vec![
            make_arm("root", root_items),
            make_arm("cand", cand_items),
        ]),
    );
    let sub_path = tmp_root.join("submission.json");
    fs::write(&sub_path, to_pretty_string(&JsonValue::Object(sub_obj))).unwrap();

    // 4. First grade -> MUST succeed (rc = 0)
    let ledger_path = pop_dir.join("lockbox_ledger.json");
    let grade1 = Command::new(bin)
        .args([
            "grade-noble-ssa0-submission",
            "--submission",
            sub_path.to_str().unwrap(),
            "--lockbox-ledger",
            ledger_path.to_str().unwrap(),
            "--population-dir",
            pop_dir.to_str().unwrap(),
            "--sealed-dir",
            sealed_dir.to_str().unwrap(),
            "--timestamp",
            "2026-12-02T19:45:00Z",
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
    assert!(grade1_dir.join("COMPLETE").exists());
    let verdict_txt = fs::read_to_string(grade1_dir.join("aggregate_verdict.json")).unwrap();
    assert!(verdict_txt.contains("\"LOCKBOX_PASS\""));

    // 5. Second replay -> MUST fail closed (exit code != 0)!
    let grade2 = Command::new(bin)
        .args([
            "grade-noble-ssa0-submission",
            "--submission",
            sub_path.to_str().unwrap(),
            "--lockbox-ledger",
            ledger_path.to_str().unwrap(),
            "--population-dir",
            pop_dir.to_str().unwrap(),
            "--sealed-dir",
            sealed_dir.to_str().unwrap(),
            "--timestamp",
            "2026-12-02T19:46:00Z",
            "--out",
            grade2_dir.to_str().unwrap(),
        ])
        .output()
        .expect("run grade2");
    assert!(
        !grade2.status.success(),
        "2nd replay MUST fail with non-zero exit code"
    );
    assert!(
        !grade2_dir.exists(),
        "refused replay must not create output dir"
    );

    let _ = fs::remove_dir_all(&tmp_root);
}

// ---------------------------------------------------------------------------
// Additive `extra_arms` (3+ arm single-use lockbox pass) tests
// ---------------------------------------------------------------------------

const FORK_SHA: &str = "3333333333333333333333333333333333333333333333333333333333333333";
const SUB_SHA: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";

fn wrong_src(c: &SealedNobleSsa0Contract) -> String {
    let params = (0..c.num_params)
        .map(|j| format!("%p{j}: i64"))
        .collect::<Vec<_>>()
        .join(", ");
    format!("fn wrong({params}) -> i64 {{\n  ret 0\n}}\n")
}

fn arm_responses(
    gen: &environment_lab::noble_ssa0_lockbox::GeneratedNobleSsa0Lockbox,
    contracts: &[SealedNobleSsa0Contract],
    solves: impl Fn(&SealedNobleSsa0Contract) -> bool,
) -> Vec<SubmittedSsa0Response> {
    contracts
        .iter()
        .map(|c| SubmittedSsa0Response {
            task_id: c.task_id.clone(),
            ssa_source: if solves(c) {
                gen.reference_ssa_by_task[&c.task_id].clone()
            } else {
                wrong_src(c)
            },
            claimed_pass: false,
        })
        .collect()
}

fn three_arm_fixture() -> (
    environment_lab::noble_ssa0_lockbox::GeneratedNobleSsa0Lockbox,
    Vec<SealedNobleSsa0Contract>,
    NobleSsa0Submission,
) {
    let gen = generate_noble_ssa0_lockbox(NOBLE_SSA0_LOCKBOX_ID).unwrap();
    let sealed_bytes = to_pretty_string(&gen.sealed_contracts_json).into_bytes();
    let contracts =
        parse_noble_ssa0_sealed_contracts(&sealed_bytes, ParseLimits::default()).unwrap();
    // candidate: all but (cohort 0|1, episode 5) => passes 46
    let cand = arm_responses(&gen, &contracts, |c| {
        !(c.episode_index == 5 && c.cohort_index < 2)
    });
    // root (G0_raw): episode 0 only => 8
    let root = arm_responses(&gen, &contracts, |c| c.episode_index == 0);
    // fork: episodes {0,1,5} => 24
    let fork = arm_responses(&gen, &contracts, |c| matches!(c.episode_index, 0 | 1 | 5));
    let sub = NobleSsa0Submission {
        lockbox_id: NOBLE_SSA0_LOCKBOX_ID.into(),
        attempt_id: "attempt-3arm".into(),
        model_label: "m".into(),
        candidate_arm_id: "g2".into(),
        candidate_sha256: CAND_SHA.into(),
        root_arm_id: "g0_raw".into(),
        root_sha256: ROOT_SHA.into(),
        arms: vec![
            SubmittedSsa0Arm {
                arm_id: "g0_raw".into(),
                responses: root,
            },
            SubmittedSsa0Arm {
                arm_id: "g2".into(),
                responses: cand,
            },
        ],
        extra_arms: vec![NobleSsa0ExtraArmSubmission {
            arm_id: "frozen_g0_fork".into(),
            model_sha256: FORK_SHA.into(),
            responses: fork,
        }],
    };
    (gen, contracts, sub)
}

#[test]
fn test_three_arm_extra_arm_exact_counts_zero_leak_and_replay_refusal() {
    let (gen, contracts, sub) = three_arm_fixture();
    let bundle = grade_noble_ssa0_submission(
        &gen.manifest,
        &contracts,
        &sub,
        SUB_SHA,
        &gen.initial_ledger,
        "2026-12-04T00:00:00Z",
    )
    .expect("3-arm grading succeeds");
    let v = &bundle.aggregate_verdict_json;
    let cmps = v
        .req_field("extra_arm_comparisons")
        .unwrap()
        .as_array()
        .unwrap();
    assert_eq!(cmps.len(), 1);
    let c = &cmps[0];
    let u = |k: &str| c.req_field(k).unwrap().as_u64().unwrap();
    assert_eq!(
        c.req_field("arm_id").unwrap().as_str(),
        Some("frozen_g0_fork")
    );
    assert_eq!(
        c.req_field("model_sha256").unwrap().as_str(),
        Some(FORK_SHA)
    );
    assert_eq!(u("passed_episodes"), 24);
    assert_eq!(u("planned_episodes"), 48);
    assert_eq!(u("candidate_only_win"), 24);
    assert_eq!(u("arm_only_win"), 2);
    assert_eq!(u("both_passed"), 22);
    assert_eq!(u("neither_passed"), 0);
    assert!((c.req_field("pass_rate").unwrap().as_f64().unwrap() - 0.5).abs() < 1e-12);
    // exact one-sided McNemar: P(X >= 24 | n = 26, p = 1/2) = (325 + 26 + 1) / 2^26
    let expected_p = 352.0 / 67_108_864.0;
    let got_p = c
        .req_field("mcnemar_p_one_sided")
        .unwrap()
        .as_f64()
        .unwrap();
    assert!((got_p - expected_p).abs() < 1e-12, "p = {got_p}");
    // Extra arm also summarized in arm_summaries, not duplicated in control_comparisons.
    assert!(v
        .req_field("arm_summaries")
        .unwrap()
        .req_field("frozen_g0_fork")
        .is_ok());
    assert_eq!(
        v.req_field("control_comparisons")
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        v.req_field("candidate_vs_root")
            .unwrap()
            .req_field("candidate_only_win")
            .unwrap()
            .as_u64(),
        Some(38)
    );
    // Aggregate-only: no per-task ids / hidden vectors / reference SSA.
    let text = to_pretty_string(v);
    assert!(!text.contains("noble_ssa0_v1_c0_e00"));
    assert!(!text.contains("hidden_vectors_raw") && !text.contains("reference_ssa"));
    // Receipt pins the extra-arm custody hash.
    assert_eq!(
        bundle
            .receipt_json
            .req_field("extra_arm_sha256")
            .unwrap()
            .req_field("frozen_g0_fork")
            .unwrap()
            .as_str(),
        Some(FORK_SHA)
    );
    // Single-use: 2nd replay of the same 3-arm session is refused.
    let err = grade_noble_ssa0_submission(
        &gen.manifest,
        &contracts,
        &sub,
        SUB_SHA,
        &bundle.updated_ledger,
        "2026-12-04T00:01:00Z",
    )
    .unwrap_err();
    assert!(err.contains("already consumed"), "{err}");
}

#[test]
fn test_two_arm_backward_compat_has_no_extra_fields() {
    let (gen, contracts, mut sub) = three_arm_fixture();
    sub.extra_arms.clear();
    let bundle = grade_noble_ssa0_submission(
        &gen.manifest,
        &contracts,
        &sub,
        SUB_SHA,
        &gen.initial_ledger,
        "2026-12-04T00:00:00Z",
    )
    .unwrap();
    assert!(bundle
        .aggregate_verdict_json
        .req_field("extra_arm_comparisons")
        .is_err());
    assert!(bundle.receipt_json.req_field("extra_arm_sha256").is_err());
    // Legacy JSON (no `extra_arms` key) parses with an empty extra-arm list.
    let legacy = format!(
        r#"{{"schema_version":"environment-lab.noble-ssa0-submission.v1","lockbox_id":"{NOBLE_SSA0_LOCKBOX_ID}","attempt_id":"a","model_label":"m","candidate_arm_id":"c","candidate_sha256":"{CAND_SHA}","root_arm_id":"r","root_sha256":"{ROOT_SHA}","arms":[{{"arm_id":"c","responses":[]}},{{"arm_id":"r","responses":[]}}]}}"#
    );
    let parsed = parse_noble_ssa0_submission(legacy.as_bytes(), ParseLimits::default()).unwrap();
    assert!(parsed.extra_arms.is_empty());
    assert_eq!(parsed.arms.len(), 2);
}

#[test]
fn test_extra_arm_fail_closed_missing_unknown_duplicate_and_forged() {
    let (gen, contracts, sub) = three_arm_fixture();
    let grade = |s: &NobleSsa0Submission| {
        grade_noble_ssa0_submission(
            &gen.manifest,
            &contracts,
            s,
            SUB_SHA,
            &gen.initial_ledger,
            "2026-12-04T00:00:00Z",
        )
    };
    // Missing task => fail closed.
    let mut missing = sub.clone();
    missing.extra_arms[0].responses.pop();
    let err = grade(&missing).unwrap_err();
    assert!(
        err.contains("frozen_g0_fork") && err.contains("expected 48"),
        "{err}"
    );
    // Unknown task id => fail closed.
    let mut unknown = sub.clone();
    unknown.extra_arms[0].responses[0].task_id = "no_such_task".into();
    assert!(grade(&unknown).unwrap_err().contains("unknown task_id"));
    // Duplicate task id (with count preserved) => fail closed.
    let mut dup = sub.clone();
    dup.extra_arms[0].responses[1].task_id = dup.extra_arms[0].responses[0].task_id.clone();
    assert!(grade(&dup).unwrap_err().contains("duplicate response"));
    // Duplicate arm id across `arms` and `extra_arms` => fail closed.
    let mut dup_arm = sub.clone();
    dup_arm.extra_arms[0].arm_id = "g2".into();
    assert!(grade(&dup_arm).unwrap_err().contains("duplicate arm_id"));
    // Forged claim in the extra arm is counted and blocks LOCKBOX_PASS.
    let mut forged = sub.clone();
    let failing_idx = contracts.iter().position(|c| c.episode_index == 2).unwrap();
    forged.extra_arms[0].responses[failing_idx].claimed_pass = true;
    let b = grade(&forged).unwrap();
    let v = &b.aggregate_verdict_json;
    assert_eq!(
        v.req_field("total_forged_claims_all_arms")
            .unwrap()
            .as_u64(),
        Some(1)
    );
    assert_eq!(
        v.req_field("decision").unwrap().as_str(),
        Some("LOCKBOX_NO_ADVANCE")
    );
    // Bad extra-arm sha is rejected at parse time.
    let bad = format!(
        r#"{{"schema_version":"environment-lab.noble-ssa0-submission.v1","lockbox_id":"x","attempt_id":"a","model_label":"m","candidate_arm_id":"c","candidate_sha256":"{CAND_SHA}","root_arm_id":"r","root_sha256":"{ROOT_SHA}","arms":[{{"arm_id":"c","responses":[]}}],"extra_arms":[{{"arm_id":"f","model_sha256":"zz","responses":[]}}]}}"#
    );
    assert!(
        parse_noble_ssa0_submission(bad.as_bytes(), ParseLimits::default())
            .unwrap_err()
            .contains("model_sha256")
    );
}

fn submission_to_json(sub: &NobleSsa0Submission) -> JsonValue {
    use std::collections::BTreeMap;
    let resp = |rs: &[SubmittedSsa0Response]| {
        JsonValue::Array(
            rs.iter()
                .map(|r| {
                    let mut m = BTreeMap::new();
                    m.insert("task_id".into(), JsonValue::String(r.task_id.clone()));
                    m.insert("ssa_source".into(), JsonValue::String(r.ssa_source.clone()));
                    m.insert("claimed_pass".into(), JsonValue::Bool(r.claimed_pass));
                    JsonValue::Object(m)
                })
                .collect(),
        )
    };
    let mut o = BTreeMap::new();
    let s = |v: &str| JsonValue::String(v.into());
    o.insert(
        "schema_version".into(),
        s("environment-lab.noble-ssa0-submission.v1"),
    );
    o.insert("lockbox_id".into(), s(&sub.lockbox_id));
    o.insert("attempt_id".into(), s(&sub.attempt_id));
    o.insert("model_label".into(), s(&sub.model_label));
    o.insert("candidate_arm_id".into(), s(&sub.candidate_arm_id));
    o.insert("candidate_sha256".into(), s(&sub.candidate_sha256));
    o.insert("root_arm_id".into(), s(&sub.root_arm_id));
    o.insert("root_sha256".into(), s(&sub.root_sha256));
    o.insert(
        "arms".into(),
        JsonValue::Array(
            sub.arms
                .iter()
                .map(|a| {
                    let mut m = BTreeMap::new();
                    m.insert("arm_id".into(), s(&a.arm_id));
                    m.insert("responses".into(), resp(&a.responses));
                    JsonValue::Object(m)
                })
                .collect(),
        ),
    );
    if !sub.extra_arms.is_empty() {
        o.insert(
            "extra_arms".into(),
            JsonValue::Array(
                sub.extra_arms
                    .iter()
                    .map(|a| {
                        let mut m = BTreeMap::new();
                        m.insert("arm_id".into(), s(&a.arm_id));
                        m.insert("model_sha256".into(), s(&a.model_sha256));
                        m.insert("responses".into(), resp(&a.responses));
                        JsonValue::Object(m)
                    })
                    .collect(),
            ),
        );
    }
    JsonValue::Object(o)
}

#[test]
fn test_cli_three_arm_single_use_session_fail_closed_then_replay_refusal() {
    let bin = env!("CARGO_BIN_EXE_environment-lab");
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let tmp_root = std::env::temp_dir().join(format!("envlab_ssa0_cli3_{nanos}"));
    let pop_dir = tmp_root.join("pop");
    let sealed_dir = tmp_root.join("sealed");
    fs::create_dir_all(&tmp_root).unwrap();
    let lockbox_id = "envlab-noble-ssa0-cli3-test-v1";
    let seal = Command::new(bin)
        .args([
            "seal-noble-ssa0-lockbox",
            "--lockbox-id",
            lockbox_id,
            "--population-dir",
            pop_dir.to_str().unwrap(),
            "--sealed-dir",
            sealed_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(seal.status.success());

    let gen = generate_noble_ssa0_lockbox(lockbox_id).unwrap();
    let sealed_bytes = to_pretty_string(&gen.sealed_contracts_json).into_bytes();
    let contracts =
        parse_noble_ssa0_sealed_contracts(&sealed_bytes, ParseLimits::default()).unwrap();
    let (_, _, mut sub) = three_arm_fixture();
    // Same procedural tasks are lockbox-id independent only by seed; rebuild responses for this id.
    sub.lockbox_id = lockbox_id.into();
    sub.arms[0].responses = arm_responses(&gen, &contracts, |c| c.episode_index == 0);
    sub.arms[1].responses = arm_responses(&gen, &contracts, |c| {
        !(c.episode_index == 5 && c.cohort_index < 2)
    });
    sub.extra_arms[0].responses =
        arm_responses(&gen, &contracts, |c| matches!(c.episode_index, 0 | 1 | 5));

    let ledger_path = pop_dir.join("lockbox_ledger.json");
    let run = |sub_path: &std::path::Path, out: &std::path::Path| {
        Command::new(bin)
            .args([
                "grade-noble-ssa0-submission",
                "--submission",
                sub_path.to_str().unwrap(),
                "--lockbox-ledger",
                ledger_path.to_str().unwrap(),
                "--population-dir",
                pop_dir.to_str().unwrap(),
                "--sealed-dir",
                sealed_dir.to_str().unwrap(),
                "--timestamp",
                "2026-12-04T00:00:00Z",
                "--out",
                out.to_str().unwrap(),
            ])
            .output()
            .unwrap()
    };

    // Missing-task extra arm => fail closed, ledger NOT consumed, no output dir.
    let mut broken = sub.clone();
    broken.extra_arms[0].responses.pop();
    let broken_path = tmp_root.join("broken.json");
    fs::write(&broken_path, to_pretty_string(&submission_to_json(&broken))).unwrap();
    let out0 = tmp_root.join("grade0");
    let r0 = run(&broken_path, &out0);
    assert!(
        !r0.status.success(),
        "missing-task extra arm must fail closed"
    );
    assert!(!out0.exists());

    // Valid 3-arm session succeeds (ledger still sealed after the failed attempt).
    let good_path = tmp_root.join("good.json");
    fs::write(&good_path, to_pretty_string(&submission_to_json(&sub))).unwrap();
    let out1 = tmp_root.join("grade1");
    let r1 = run(&good_path, &out1);
    assert!(
        r1.status.success(),
        "3-arm grade failed: {}",
        String::from_utf8_lossy(&r1.stderr)
    );
    let verdict = fs::read_to_string(out1.join("aggregate_verdict.json")).unwrap();
    assert!(verdict.contains("\"extra_arm_comparisons\""));
    assert!(verdict.contains("\"arm_only_win\": 2"));
    assert!(verdict.contains("\"candidate_only_win\": 24"));
    assert!(!verdict.contains("noble_ssa0_v1_c0_e00"));

    // 2nd replay of the same 3-arm session is refused.
    let out2 = tmp_root.join("grade2");
    let r2 = run(&good_path, &out2);
    assert!(!r2.status.success(), "2nd replay MUST be refused");
    assert!(!out2.exists());
    let _ = fs::remove_dir_all(&tmp_root);
}

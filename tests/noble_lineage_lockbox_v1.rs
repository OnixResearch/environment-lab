use environment_lab::json::{to_pretty_string, JsonValue, ParseLimits};
use environment_lab::noble_lineage_lockbox_v1::{
    canonical_common_128_inputs, eval_noble_bv64_independent, exact_family_clustered_sign_flip_p2,
    family_clustered_bootstrap_ci, generate_noble_lineage_v1_lockbox,
    grade_noble_lineage_v1_submission, lockbox_24_families,
    parse_noble_lineage_v1_sealed_contracts, semantic_128vec_sha256_and_u64,
    verify_noble_lineage_v1_public_zero_leak, NobleLineageV1Submission, SubmittedNobleArm,
    SubmittedNobleResponse, ARM_TYPED_ENUMERATIVE_BASELINE, FAMILY_COUNT_V1,
    NOBLE_LINEAGE_LOCKBOX_V1_ID, REQUIRED_PER_SEED_ROLES, REQUIRED_SEED_COUNT_V1,
    SEED_ARM_GEN1_FLAT_LINEAGE, SEED_ARM_GEN2_FLAT_LINEAGE, SEED_ARM_GEN3_FLAT_LINEAGE,
    TOTAL_EPISODES_V1,
};
use std::collections::BTreeMap;

#[test]
fn test_seal_zero_leak_and_min_2_idiom_edit_distance() {
    let gen = generate_noble_lineage_v1_lockbox(NOBLE_LINEAGE_LOCKBOX_V1_ID)
        .expect("generate lockbox v1");
    assert_eq!(gen.manifest.family_count, FAMILY_COUNT_V1);
    assert_eq!(gen.manifest.total_episodes, TOTAL_EPISODES_V1);
    assert!(gen.manifest.min_idiom_edit_distance_vs_train_forge >= 2);
    assert!(gen.manifest.min_token_levenshtein_vs_train_forge >= 2);

    let pub_bytes = to_pretty_string(&gen.public_tasks_json).into_bytes();
    verify_noble_lineage_v1_public_zero_leak(
        &pub_bytes,
        Some(&gen.manifest),
        ParseLimits::default(),
    )
    .expect("zero leak check should pass");

    // Mutating expected to non-empty must fail zero-leak check
    let mut tampered = String::from_utf8(pub_bytes).unwrap();
    tampered = tampered.replacen("\"expected\": {}", "\"expected\": {\"y\": 1}", 1);
    assert!(verify_noble_lineage_v1_public_zero_leak(
        tampered.as_bytes(),
        None,
        ParseLimits::default()
    )
    .is_err());
}

#[test]
fn test_common_input_semantic_hash_identical_for_equivalent_ast() {
    let inputs = canonical_common_128_inputs();
    assert_eq!(inputs.len(), 128);
    // (a - b) * (a + b) vs a^2 - b^2 on 4-arg stack (drop c, d first)
    let prog_factored = "def solve [ drop drop over over - [ + ] dip * ]";
    let prog_diffsq = "def solve [ drop drop dup * [ dup * ] dip - ]";
    let mut outs_a = Vec::with_capacity(128);
    let mut outs_b = Vec::with_capacity(128);
    for row in &inputs {
        outs_a.push(eval_noble_bv64_independent(prog_factored, row).expect("eval factored"));
        outs_b.push(eval_noble_bv64_independent(prog_diffsq, row).expect("eval diffsq"));
    }
    assert_eq!(outs_a, outs_b);
    let (sha_a, u64_a) = semantic_128vec_sha256_and_u64(&outs_a);
    let (sha_b, u64_b) = semantic_128vec_sha256_and_u64(&outs_b);
    assert_eq!(sha_a, sha_b);
    assert_eq!(u64_a, u64_b);
}

#[test]
fn test_noble_vm_fail_closed_on_malicious_or_opaque_programs() {
    assert!(eval_noble_bv64_independent("def solve [ + + + + ]", &[1, 2, 3, 4]).is_err());
    assert!(eval_noble_bv64_independent("def solve [ lib_g2_0 ]", &[1, 2, 3, 4]).is_err());
    assert!(eval_noble_bv64_independent("def solve [ + ]", &[1, 2, 3, 4]).is_err());
    assert!(eval_noble_bv64_independent("def solve [ [ + ]", &[1, 2, 3, 4]).is_err());
    assert!(eval_noble_bv64_independent("not a noble program", &[1, 2, 3, 4]).is_err());
}

#[test]
fn test_family_level_scoring_single_use_and_forged_claims() {
    let gen = generate_noble_lineage_v1_lockbox(NOBLE_LINEAGE_LOCKBOX_V1_ID).unwrap();
    let sealed_bytes = to_pretty_string(&gen.sealed_contracts_json).into_bytes();
    let contracts =
        parse_noble_lineage_v1_sealed_contracts(&sealed_bytes, ParseLimits::default()).unwrap();
    let families = lockbox_24_families();

    // Helper: build an arm that solves first `n_full` families on BOTH variants,
    // plus optionally 1 variant only on the next family (must NOT count as family pass!).
    let make_arm = |arm_id: &str,
                    seed_index: Option<usize>,
                    role: &str,
                    n_full: usize,
                    half_extra: bool,
                    forge_claim: bool|
     -> SubmittedNobleArm {
        let mut responses = Vec::with_capacity(contracts.len());
        for c in &contracts {
            let solve_this = c.family_index < n_full
                || (half_extra && c.family_index == n_full && c.variant_index == 0);
            let src = if solve_this {
                families[c.family_index].ref_noble_source(c.constant_k)
            } else {
                "def solve [ + + + ]".to_string()
            };
            let claimed =
                forge_claim && !solve_this && c.family_index == 23 && c.variant_index == 1;
            responses.push(SubmittedNobleResponse {
                task_id: c.task_id.clone(),
                noble_source_unconstrained: src.clone(),
                noble_source_constrained: src,
                claimed_public_pass_unconstrained: claimed,
                claimed_public_pass_constrained: false,
            });
        }
        SubmittedNobleArm {
            arm_id: arm_id.to_string(),
            seed_index,
            role: role.to_string(),
            responses,
        }
    };

    let mut arms = Vec::new();
    for s in 0..REQUIRED_SEED_COUNT_V1 {
        for role in REQUIRED_PER_SEED_ROLES {
            let (n_full, half) = match role {
                SEED_ARM_GEN1_FLAT_LINEAGE => (4, true), // 4 full + 1 half = MUST score 4 families, 9 tasks!
                SEED_ARM_GEN2_FLAT_LINEAGE => (10, false),
                SEED_ARM_GEN3_FLAT_LINEAGE => (16, false),
                "ctrl_continued_bootstrap" => (1, false),
                "ctrl_frozen_gen0_producer" => (5, false),
                _ => (0, false),
            };
            arms.push(make_arm(
                &format!("seed{s}_{role}"),
                Some(s),
                role,
                n_full,
                half,
                false,
            ));
        }
    }
    arms.push(make_arm(
        ARM_TYPED_ENUMERATIVE_BASELINE,
        None,
        ARM_TYPED_ENUMERATIVE_BASELINE,
        3,
        false,
        false,
    ));

    let sub = NobleLineageV1Submission {
        lockbox_id: NOBLE_LINEAGE_LOCKBOX_V1_ID.into(),
        attempt_id: "test-attempt".into(),
        model_label: "RWKV7-G1j-1.5B".into(),
        device_name: "test-device".into(),
        candidate_arm_id: "seed0_gen3_flat_lineage".into(),
        candidate_sha256: "abc".into(),
        root_arm_id: "seed0_gen0_bootstrap".into(),
        root_sha256: "def".into(),
        seed_count: REQUIRED_SEED_COUNT_V1,
        arms,
    };

    let bundle = grade_noble_lineage_v1_submission(
        &gen.manifest,
        &contracts,
        &sub,
        "subsha",
        &gen.initial_ledger,
        "2026-11-30T17:30:00Z",
    )
    .expect("first grade should succeed");

    // Verify decision passes and half-variant did NOT count as family pass!
    assert_eq!(
        bundle
            .aggregate_verdict_json
            .req_field("decision")
            .ok()
            .and_then(JsonValue::as_str),
        Some("LOCKBOX_PASS_EXTERNAL_LINEAGE")
    );
    let g1_summary = bundle
        .aggregate_verdict_json
        .req_field("role_3seed_summary")
        .unwrap()
        .req_field(SEED_ARM_GEN1_FLAT_LINEAGE)
        .unwrap();
    let g1_fams = g1_summary
        .req_field("unconstrained_families_per_seed")
        .unwrap()
        .as_array()
        .unwrap();
    let g1_tasks = g1_summary
        .req_field("unconstrained_tasks_per_seed")
        .unwrap()
        .as_array()
        .unwrap();
    assert_eq!(g1_fams[0].as_u64(), Some(4)); // 4 full families (half variant excluded!)
    assert_eq!(g1_tasks[0].as_u64(), Some(9)); // 4*2 + 1 = 9 tasks

    // 2nd replay on updated ledger MUST be refused!
    let replay_err = grade_noble_lineage_v1_submission(
        &gen.manifest,
        &contracts,
        &sub,
        "subsha",
        &bundle.updated_ledger,
        "2026-11-30T17:31:00Z",
    );
    assert!(replay_err.is_err(), "2nd replay must be refused");

    // Forged claim detection
    let mut forged_sub = sub.clone();
    forged_sub.arms[0] = make_arm("seed0_base_frozen", Some(0), "base_frozen", 0, false, true);
    let forged_bundle = grade_noble_lineage_v1_submission(
        &gen.manifest,
        &contracts,
        &forged_sub,
        "subsha2",
        &gen.initial_ledger,
        "2026-11-30T17:32:00Z",
    )
    .unwrap();
    assert_eq!(
        forged_bundle
            .aggregate_verdict_json
            .req_field("total_forged_claims_all_arms")
            .ok()
            .and_then(JsonValue::as_u64),
        Some(1)
    );
    assert_eq!(
        forged_bundle
            .aggregate_verdict_json
            .req_field("decision")
            .ok()
            .and_then(JsonValue::as_str),
        Some("LOCKBOX_NO_ADVANCE")
    );

    // Verify exact clustered sign-flip permutation p2
    let mut diffs = vec![0i32; 24];
    for d in diffs.iter_mut().take(10) {
        *d = 3;
    }
    let p2 = exact_family_clustered_sign_flip_p2(&diffs);
    assert!((p2 - (2.0 / 1024.0)).abs() < 1e-12);
    let (mean_d, ci_lo, lcb95, ci_hi) = family_clustered_bootstrap_ci(&diffs, 3, 42);
    assert!(mean_d > 0.3 && lcb95 > 0.0 && ci_lo <= lcb95 && lcb95 <= ci_hi);

    // Silence unused BTreeMap warning if needed
    let _ = BTreeMap::<String, usize>::new();
}

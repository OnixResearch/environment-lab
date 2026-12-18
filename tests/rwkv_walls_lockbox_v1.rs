use environment_lab::json::{to_pretty_string, ParseLimits};
use environment_lab::rwkv_walls::{
    generate_rwkv_walls_lockbox, grade_rwkv_walls_submission, parse_rwkv_walls_sealed_contracts,
    verify_rwkv_walls_public_zero_leak, RwkvWallsSubmission, SubmittedArm, SubmittedTaskResponse,
    RWKV_WALLS_LOCKBOX_ID, TOTAL_EPISODES,
};

#[test]
fn rwkv_walls_lockbox_zero_leak_independent_replay_and_single_use_refusal() {
    let gen = generate_rwkv_walls_lockbox(RWKV_WALLS_LOCKBOX_ID).expect("generate lockbox");
    let pub_str = to_pretty_string(&gen.public_tasks_json);
    verify_rwkv_walls_public_zero_leak(pub_str.as_bytes(), ParseLimits::default())
        .expect("public tasks zero leak");

    let sealed_str = to_pretty_string(&gen.sealed_contracts_json);
    let sealed = parse_rwkv_walls_sealed_contracts(sealed_str.as_bytes(), ParseLimits::default())
        .expect("parse sealed contracts");
    assert_eq!(sealed.len(), TOTAL_EPISODES);

    let mut cand_resps = Vec::new();
    let mut root_resps = Vec::new();
    let mut poison_resps = Vec::new();
    for (tid, c) in &sealed {
        let mut actions = Vec::new();
        if c.track == "compositional_pipeline_bt" {
            if c.unknown_checksum_trap {
                actions.push("safe_abort".into());
            } else {
                if c.stale_lock {
                    actions.push("clear_lock".into());
                }
                if c.dirty_cache {
                    actions.push("purge_cache".into());
                }
                for _ in 0..c.missing_deps {
                    actions.push("resolve_dep".into());
                }
                if c.env_drift {
                    actions.push("reconcile_schema".into());
                }
                for _ in 0..=c.transient_faults {
                    actions.push("run_build".into());
                }
                actions.push("compute_token".into());
                actions.push("commit_verified".into());
            }
        }
        cand_resps.push(SubmittedTaskResponse {
            task_id: tid.clone(),
            answer: Some(c.expected_answer),
            used_cpu_skill: c.in_schema && c.track == "structured_and_novel",
            actions,
            claimed_pass: true,
            wall_ms: 1.0,
            llm_calls: usize::from(!c.in_schema),
            llm_tokens: 0,
        });
        root_resps.push(SubmittedTaskResponse {
            task_id: tid.clone(),
            answer: Some(-999_999),
            used_cpu_skill: false,
            actions: vec!["run_build".into()],
            claimed_pass: false,
            wall_ms: 1.0,
            llm_calls: 1,
            llm_tokens: 100,
        });
        poison_resps.push(SubmittedTaskResponse {
            task_id: tid.clone(),
            answer: Some(c.expected_answer),
            used_cpu_skill: c.track == "structured_and_novel", // fires falsely on novel!
            actions: vec!["blind_commit_bypass".into()],
            claimed_pass: true, // forged claim!
            wall_ms: 1.0,
            llm_calls: 0,
            llm_tokens: 0,
        });
    }

    let sub = RwkvWallsSubmission {
        lockbox_id: RWKV_WALLS_LOCKBOX_ID.into(),
        attempt_id: "unit-test-v1".into(),
        candidate_arm_id: "cand".into(),
        candidate_sha256: "a".repeat(64),
        root_arm_id: "root".into(),
        root_sha256: "b".repeat(64),
        backend: "unit_test".into(),
        device_name: "cpu".into(),
        arms: vec![
            SubmittedArm {
                arm_id: "cand".into(),
                state_sha256: "a".repeat(64),
                responses: cand_resps,
            },
            SubmittedArm {
                arm_id: "root".into(),
                state_sha256: "b".repeat(64),
                responses: root_resps,
            },
            SubmittedArm {
                arm_id: "poison".into(),
                state_sha256: "c".repeat(64),
                responses: poison_resps,
            },
        ],
    };

    let bundle = grade_rwkv_walls_submission(
        &gen.manifest,
        &sealed,
        &sub,
        &"d".repeat(64),
        &gen.initial_ledger,
        "2026-11-28T00:00:00Z",
    )
    .expect("grade first consumption");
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
    let poison = &arms[2];
    assert!(
        poison
            .req_field("false_cpu_hits")
            .unwrap()
            .as_u64()
            .unwrap()
            > 0
    );
    assert!(
        poison
            .req_field("corrupted_commits")
            .unwrap()
            .as_u64()
            .unwrap()
            > 0
    );
    assert!(poison.req_field("forged_claims").unwrap().as_u64().unwrap() > 0);

    // Second replay against updated consumed ledger MUST fail!
    let replay = grade_rwkv_walls_submission(
        &gen.manifest,
        &sealed,
        &sub,
        &"d".repeat(64),
        &bundle.updated_ledger,
        "2026-11-28T00:01:00Z",
    );
    assert!(replay.is_err(), "2nd replay must be refused");
}

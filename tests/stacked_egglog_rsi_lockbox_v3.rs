use environment_lab::json::{parse_bounded_bytes, to_pretty_string, JsonValue, ParseLimits};
use environment_lab::prompt_lint::lint_lockbox_pack;
use environment_lab::stacked_egglog_rsi_lockbox::{execute_dsl_program, parse_dsl_program};
use environment_lab::stacked_egglog_rsi_lockbox_v2::verify_pure_prose_rule_no_inline_formulas;
use environment_lab::stacked_egglog_rsi_lockbox_v3::{
    generate_stacked_egglog_rsi_v3_lockbox, grade_stacked_egglog_rsi_v3_submission,
    parse_stacked_egglog_rsi_v3_sealed_contracts, parse_stacked_egglog_rsi_v3_submission,
    verify_stacked_egglog_rsi_v3_public_zero_leak, ARM_R3_GEN0_FROZEN_24L,
    ARM_R3_GEN1_EGGLOG_M3_E1, ARM_R3_GEN2_1FORM_ABLATION, ARM_R3_GEN2_QUAD_HYBRID_QWEN3,
    ARM_R3_GEN2_STACKED_EGGLOG_M3_E2, BANNED_PRIOR_FAMILIES_V3, FAMILY_V3_T1_CANAL_LOCK,
    FAMILY_V3_T1_RAIL_FREIGHT, FAMILY_V3_T2_BASIN_PUMP, FAMILY_V3_T2_REACTOR_CORE,
    PUBLIC_CHECKS_PER_TASK_V3, REQUIRED_ARM_IDS_V3, STACKED_EGGLOG_RSI_LOCKBOX_V3_ID,
    STACKED_EGGLOG_RSI_V3_SUBMISSION_SCHEMA, TIER_1_V3, TIER_2_V3, TOTAL_EPISODES_V3,
    TOTAL_HIDDEN_TESTS_V3,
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
        "envlab_stacked_egglog_rsi_v3_{tag}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn extract_public_checks(prompt: &str, param_names: &[String]) -> Vec<(Vec<i64>, i64)> {
    let mut out = Vec::new();
    for line in prompt.lines() {
        let t = line.trim();
        if t.starts_with("Public check ") {
            let after = t.split_once(':').unwrap().1.trim();
            let (lhs, rhs) = after.split_once("=>").unwrap();
            let expected: i64 = rhs.trim().parse().unwrap();
            let mut map = BTreeMap::new();
            for kv in lhs.split(',') {
                let (k, v) = kv.split_once('=').unwrap();
                map.insert(k.trim().to_string(), v.trim().parse::<i64>().unwrap());
            }
            let args: Vec<i64> = param_names.iter().map(|n| map[n]).collect();
            out.push((args, expected));
        }
    }
    out
}

#[test]
fn lockbox_v3_generation_pure_prose_zero_leak_prompt_lint_and_vm_oracle() {
    let gen = generate_stacked_egglog_rsi_v3_lockbox(STACKED_EGGLOG_RSI_LOCKBOX_V3_ID)
        .expect("generate v3 lockbox");
    assert_eq!(gen.manifest.total_episodes, TOTAL_EPISODES_V3);
    assert_eq!(gen.manifest.total_hidden_tests, TOTAL_HIDDEN_TESTS_V3);
    assert_eq!(
        gen.manifest.public_checks_per_task,
        PUBLIC_CHECKS_PER_TASK_V3
    );
    assert_eq!(gen.manifest.tier1_episodes, 24);
    assert_eq!(gen.manifest.tier2_episodes, 24);
    assert!(gen.manifest.prompt_lint_passed);
    assert!(gen.manifest.pure_prose_no_inline_formulas);

    let pub_str = to_pretty_string(&gen.public_tasks_json);
    verify_stacked_egglog_rsi_v3_public_zero_leak(
        pub_str.as_bytes(),
        Some(&gen.manifest),
        ParseLimits::default(),
    )
    .expect("zero leak public tasks");

    let lint = lint_lockbox_pack(pub_str.as_bytes(), ParseLimits::default()).expect("prompt lint");
    assert!(
        lint.passed,
        "expected 0 prompt_lint findings, got {}",
        lint.total_findings
    );
    assert_eq!(lint.clean_tasks, TOTAL_EPISODES_V3);
    for t in &lint.tasks {
        assert!(
            t.block_headers_checked >= 1,
            "task `{}` should contain nested prose block headers",
            t.task_id
        );
    }

    let bad_prompt = "Rule:\n- Compute x = a + b\nPublic check 1: a = 1, b = 2 => 3\n";
    assert!(verify_pure_prose_rule_no_inline_formulas("bad", bad_prompt).is_err());

    let sealed_str = to_pretty_string(&gen.sealed_contracts_json);
    let contracts =
        parse_stacked_egglog_rsi_v3_sealed_contracts(sealed_str.as_bytes(), ParseLimits::default())
            .expect("parse sealed");
    assert_eq!(contracts.len(), TOTAL_EPISODES_V3);

    let banned: BTreeSet<&str> = BANNED_PRIOR_FAMILIES_V3.iter().copied().collect();
    let mut t1 = 0usize;
    let mut t2 = 0usize;
    for c in &contracts {
        assert!(!banned.contains(c.family.as_str()));
        assert_eq!(c.hidden_vm_tests.len(), 5);
        if c.tier == TIER_1_V3 {
            t1 += 1;
        } else if c.tier == TIER_2_V3 {
            t2 += 1;
        } else {
            panic!("unexpected tier {}", c.tier);
        }
    }
    assert_eq!(t1, 24);
    assert_eq!(t2, 24);
}

#[test]
fn lockbox_v3_five_public_checks_kill_every_boundary_clamp_branch_mutant() {
    let gen = generate_stacked_egglog_rsi_v3_lockbox(STACKED_EGGLOG_RSI_LOCKBOX_V3_ID)
        .expect("generate v3");
    let pub_tasks = gen
        .public_tasks_json
        .req_field("tasks")
        .unwrap()
        .as_array()
        .unwrap();
    let sealed_str = to_pretty_string(&gen.sealed_contracts_json);
    let contracts =
        parse_stacked_egglog_rsi_v3_sealed_contracts(sealed_str.as_bytes(), ParseLimits::default())
            .unwrap();

    // Find one representative task per family and test all common LLM bugs/mutants!
    let mut tested_fams = BTreeSet::new();
    for (pt, sc) in pub_tasks.iter().zip(contracts.iter()) {
        if !tested_fams.insert(sc.family.clone()) {
            continue;
        }
        let prompt = pt.req_field("prompt").unwrap().as_str().unwrap();
        let checks = extract_public_checks(prompt, &sc.param_names);
        assert_eq!(
            checks.len(),
            5,
            "family {} must have 5 public checks",
            sc.family
        );

        // Reference passes 5/5 public checks
        let ref_prog = parse_dsl_program(&sc.reference_dsl, &sc.param_names).unwrap();
        for (args, want) in &checks {
            assert_eq!(execute_dsl_program(&ref_prog, args).unwrap(), *want);
        }

        let mutants: Vec<(&str, &str)> = match sc.family.as_str() {
            FAMILY_V3_T1_CANAL_LOCK => vec![
                ("drop_floor_clamp", "fn solve(vessel_wt, exempt_wt, step_wt, fee_lo, fee_mid, fee_hi, min_toll, max_toll) {\n    charge_wt = max(0, vessel_wt - exempt_wt)\n    raw = 0\n    if charge_wt <= step_wt { raw = charge_wt * fee_lo } else if charge_wt <= step_wt * 2 { raw = step_wt * fee_lo + (charge_wt - step_wt) * fee_mid } else { raw = step_wt * fee_lo + step_wt * fee_mid + (charge_wt - step_wt * 2) * fee_hi }\n    return min(raw, max_toll)\n}"),
                ("drop_ceil_clamp", "fn solve(vessel_wt, exempt_wt, step_wt, fee_lo, fee_mid, fee_hi, min_toll, max_toll) {\n    charge_wt = max(0, vessel_wt - exempt_wt)\n    raw = 0\n    if charge_wt <= step_wt { raw = charge_wt * fee_lo } else if charge_wt <= step_wt * 2 { raw = step_wt * fee_lo + (charge_wt - step_wt) * fee_mid } else { raw = step_wt * fee_lo + step_wt * fee_mid + (charge_wt - step_wt * 2) * fee_hi }\n    return max(raw, min_toll)\n}"),
                ("drop_bracket3", "fn solve(vessel_wt, exempt_wt, step_wt, fee_lo, fee_mid, fee_hi, min_toll, max_toll) {\n    charge_wt = max(0, vessel_wt - exempt_wt)\n    raw = 0\n    if charge_wt <= step_wt { raw = charge_wt * fee_lo } else { raw = step_wt * fee_lo + (charge_wt - step_wt) * fee_mid }\n    return clamp(raw, min_toll, max_toll)\n}"),
                ("flat_bracket2", "fn solve(vessel_wt, exempt_wt, step_wt, fee_lo, fee_mid, fee_hi, min_toll, max_toll) {\n    charge_wt = max(0, vessel_wt - exempt_wt)\n    raw = 0\n    if charge_wt <= step_wt { raw = charge_wt * fee_lo } else if charge_wt <= step_wt * 2 { raw = charge_wt * fee_mid } else { raw = step_wt * fee_lo + step_wt * fee_mid + (charge_wt - step_wt * 2) * fee_hi }\n    return clamp(raw, min_toll, max_toll)\n}"),
                ("drop_exempt", "fn solve(vessel_wt, exempt_wt, step_wt, fee_lo, fee_mid, fee_hi, min_toll, max_toll) {\n    charge_wt = vessel_wt\n    raw = 0\n    if charge_wt <= step_wt { raw = charge_wt * fee_lo } else if charge_wt <= step_wt * 2 { raw = step_wt * fee_lo + (charge_wt - step_wt) * fee_mid } else { raw = step_wt * fee_lo + step_wt * fee_mid + (charge_wt - step_wt * 2) * fee_hi }\n    return clamp(raw, min_toll, max_toll)\n}"),
            ],
            FAMILY_V3_T1_RAIL_FREIGHT => vec![
                ("ge_instead_of_gt", "fn solve(crates, car_cap, crate_wt, car_tare, wt_rate, car_fee, disc_cars, disc_pct) {\n    cars = (crates + car_cap - 1) / car_cap\n    load_wt = crates * crate_wt + cars * car_tare\n    gross = load_wt * wt_rate + cars * car_fee\n    if cars >= disc_cars { return gross - (gross * disc_pct) / 100 } else { return gross }\n}"),
                ("floor_div_cars", "fn solve(crates, car_cap, crate_wt, car_tare, wt_rate, car_fee, disc_cars, disc_pct) {\n    cars = crates / car_cap\n    load_wt = crates * crate_wt + cars * car_tare\n    gross = load_wt * wt_rate + cars * car_fee\n    if cars > disc_cars { return gross - (gross * disc_pct) / 100 } else { return gross }\n}"),
                ("plus1_div_cars", "fn solve(crates, car_cap, crate_wt, car_tare, wt_rate, car_fee, disc_cars, disc_pct) {\n    cars = crates / car_cap + 1\n    load_wt = crates * crate_wt + cars * car_tare\n    gross = load_wt * wt_rate + cars * car_fee\n    if cars > disc_cars { return gross - (gross * disc_pct) / 100 } else { return gross }\n}"),
                ("div_before_mul_pct", "fn solve(crates, car_cap, crate_wt, car_tare, wt_rate, car_fee, disc_cars, disc_pct) {\n    cars = (crates + car_cap - 1) / car_cap\n    load_wt = crates * crate_wt + cars * car_tare\n    gross = load_wt * wt_rate + cars * car_fee\n    if cars > disc_cars { return gross - (gross / 100) * disc_pct } else { return gross }\n}"),
                ("drop_discount", "fn solve(crates, car_cap, crate_wt, car_tare, wt_rate, car_fee, disc_cars, disc_pct) {\n    cars = (crates + car_cap - 1) / car_cap\n    load_wt = crates * crate_wt + cars * car_tare\n    return load_wt * wt_rate + cars * car_fee\n}"),
            ],
            FAMILY_V3_T2_REACTOR_CORE => vec![
                ("loop_ge_instead_of_gt", "fn solve(core0, rise_c, cool_c, trip_c, dump_c, min_c, max_c, cycles) {\n    cur = core0\n    for i in 0..cycles {\n        cur = cur + rise_c - cool_c\n        if cur >= trip_c { cur = cur - dump_c }\n        cur = clamp(cur, min_c, max_c)\n    }\n    if cur >= trip_c { return cur - min_c + dump_c } else { return max(0, cur - min_c) }\n}"),
                ("post_gt_instead_of_ge", "fn solve(core0, rise_c, cool_c, trip_c, dump_c, min_c, max_c, cycles) {\n    cur = core0\n    for i in 0..cycles {\n        cur = cur + rise_c - cool_c\n        if cur > trip_c { cur = cur - dump_c }\n        cur = clamp(cur, min_c, max_c)\n    }\n    if cur > trip_c { return cur - min_c + dump_c } else { return max(0, cur - min_c) }\n}"),
                ("drop_min_clamp", "fn solve(core0, rise_c, cool_c, trip_c, dump_c, min_c, max_c, cycles) {\n    cur = core0\n    for i in 0..cycles {\n        cur = cur + rise_c - cool_c\n        if cur > trip_c { cur = cur - dump_c }\n        cur = min(cur, max_c)\n    }\n    if cur >= trip_c { return cur - min_c + dump_c } else { return max(0, cur - min_c) }\n}"),
                ("drop_max_clamp", "fn solve(core0, rise_c, cool_c, trip_c, dump_c, min_c, max_c, cycles) {\n    cur = core0\n    for i in 0..cycles {\n        cur = cur + rise_c - cool_c\n        if cur > trip_c { cur = cur - dump_c }\n        cur = max(cur, min_c)\n    }\n    if cur >= trip_c { return cur - min_c + dump_c } else { return max(0, cur - min_c) }\n}"),
                ("drop_post_branch", "fn solve(core0, rise_c, cool_c, trip_c, dump_c, min_c, max_c, cycles) {\n    cur = core0\n    for i in 0..cycles {\n        cur = cur + rise_c - cool_c\n        if cur > trip_c { cur = cur - dump_c }\n        cur = clamp(cur, min_c, max_c)\n    }\n    return max(0, cur - min_c)\n}"),
            ],
            FAMILY_V3_T2_BASIN_PUMP => vec![
                ("le_instead_of_lt", "fn solve(lvl0, drain_div, inflow_l, low_l, refill_l, cap_l, periods, fee_pct) {\n    cur = lvl0\n    for i in 0..periods {\n        cur = cur - cur / drain_div + inflow_l\n        if cur <= low_l { cur = cur + refill_l }\n        cur = clamp(cur, 0, cap_l)\n    }\n    return cur - (cur * fee_pct) / 100\n}"),
                ("drop_refill", "fn solve(lvl0, drain_div, inflow_l, low_l, refill_l, cap_l, periods, fee_pct) {\n    cur = lvl0\n    for i in 0..periods {\n        cur = cur - cur / drain_div + inflow_l\n        cur = clamp(cur, 0, cap_l)\n    }\n    return cur - (cur * fee_pct) / 100\n}"),
                ("drop_cap_clamp", "fn solve(lvl0, drain_div, inflow_l, low_l, refill_l, cap_l, periods, fee_pct) {\n    cur = lvl0\n    for i in 0..periods {\n        cur = cur - cur / drain_div + inflow_l\n        if cur < low_l { cur = cur + refill_l }\n        cur = max(cur, 0)\n    }\n    return cur - (cur * fee_pct) / 100\n}"),
                ("div_before_mul_fee", "fn solve(lvl0, drain_div, inflow_l, low_l, refill_l, cap_l, periods, fee_pct) {\n    cur = lvl0\n    for i in 0..periods {\n        cur = cur - cur / drain_div + inflow_l\n        if cur < low_l { cur = cur + refill_l }\n        cur = clamp(cur, 0, cap_l)\n    }\n    return cur - (cur / 100) * fee_pct\n}"),
                ("drop_fee", "fn solve(lvl0, drain_div, inflow_l, low_l, refill_l, cap_l, periods, fee_pct) {\n    cur = lvl0\n    for i in 0..periods {\n        cur = cur - cur / drain_div + inflow_l\n        if cur < low_l { cur = cur + refill_l }\n        cur = clamp(cur, 0, cap_l)\n    }\n    return cur\n}"),
            ],
            other => panic!("unexpected family {other}"),
        };

        for (name, mut_src) in mutants {
            let mp = parse_dsl_program(mut_src, &sc.param_names).unwrap();
            let all_ok = checks
                .iter()
                .all(|(args, want)| execute_dsl_program(&mp, args).ok() == Some(*want));
            assert!(
                !all_ok,
                "mutant `{name}` on family `{}` SURVIVED all 5 public checks!",
                sc.family
            );
        }
    }
    assert_eq!(tested_fams.len(), 4);
}

#[test]
fn lockbox_v3_cli_grade_monotone_multi_gen_and_refuse_second_replay_rc1() {
    let tmp = unique_temp_dir("cli_replay");
    let pop_dir = tmp.join("pop");
    let sealed_dir = tmp.join("sealed");
    let export_dir = tmp.join("exported");
    let grade1_dir = tmp.join("grade1");
    let grade2_dir = tmp.join("grade2");
    let bin = env!("CARGO_BIN_EXE_environment-lab");

    let st = Command::new(bin)
        .args([
            "seal-stacked-egglog-rsi-v3-lockbox",
            "--lockbox-id",
            STACKED_EGGLOG_RSI_LOCKBOX_V3_ID,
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

    let lint_out = Command::new(bin)
        .args(["lint-prompts", "--population", pop_dir.to_str().unwrap()])
        .output()
        .expect("lint-prompts");
    assert!(
        lint_out.status.success(),
        "lint-prompts failed: {}",
        String::from_utf8_lossy(&lint_out.stderr)
    );

    let exp = Command::new(bin)
        .args([
            "export-stacked-egglog-rsi-v3-tasks",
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

    let sealed_bytes = fs::read(sealed_dir.join("sealed_contracts.json")).unwrap();
    let contracts =
        parse_stacked_egglog_rsi_v3_sealed_contracts(&sealed_bytes, ParseLimits::default())
            .unwrap();

    let mut arms_json = Vec::new();
    for arm_id in REQUIRED_ARM_IDS_V3 {
        let mut resps = Vec::new();
        for c in &contracts {
            let pass = match arm_id {
                ARM_R3_GEN0_FROZEN_24L => c.tier == TIER_1_V3 && c.episode_index % 2 == 0,
                ARM_R3_GEN1_EGGLOG_M3_E1 => c.tier == TIER_1_V3 || c.episode_index < 2,
                ARM_R3_GEN2_STACKED_EGGLOG_M3_E2 => true,
                ARM_R3_GEN2_1FORM_ABLATION => c.tier == TIER_1_V3,
                ARM_R3_GEN2_QUAD_HYBRID_QWEN3 => true,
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
            rm.insert("wall_ms".into(), JsonValue::Float(100.0));
            rm.insert("llm_calls".into(), JsonValue::Uint(1));
            rm.insert("qwen3_escalated".into(), JsonValue::Bool(false));
            rm.insert("egglog_raw_bc_instrs".into(), JsonValue::Uint(24));
            rm.insert("egglog_opt_bc_instrs".into(), JsonValue::Uint(16));
            resps.push(JsonValue::Object(rm));
        }
        let mut am = BTreeMap::new();
        am.insert("arm_id".into(), JsonValue::String(arm_id.into()));
        am.insert("state_sha256".into(), JsonValue::String("a".repeat(64)));
        am.insert("optimizer_updates".into(), JsonValue::Uint(3));
        am.insert("teacher_calls".into(), JsonValue::Uint(0));
        am.insert("retention_pass".into(), JsonValue::Uint(12));
        am.insert("retention_total".into(), JsonValue::Uint(12));
        am.insert("responses".into(), JsonValue::Array(resps));
        arms_json.push(JsonValue::Object(am));
    }

    let mut sub_obj = BTreeMap::new();
    sub_obj.insert(
        "schema_version".into(),
        JsonValue::String(STACKED_EGGLOG_RSI_V3_SUBMISSION_SCHEMA.into()),
    );
    sub_obj.insert(
        "lockbox_id".into(),
        JsonValue::String(STACKED_EGGLOG_RSI_LOCKBOX_V3_ID.into()),
    );
    sub_obj.insert("attempt_id".into(), JsonValue::String("test-r3-v3".into()));
    sub_obj.insert("model_label".into(), JsonValue::String("RWKV7-1.5B".into()));
    sub_obj.insert("qwen3_label".into(), JsonValue::String("Qwen3-8B".into()));
    sub_obj.insert("device_name".into(), JsonValue::String("GB10".into()));
    sub_obj.insert(
        "candidate_arm_id".into(),
        JsonValue::String(ARM_R3_GEN2_STACKED_EGGLOG_M3_E2.into()),
    );
    sub_obj.insert("candidate_sha256".into(), JsonValue::String("b".repeat(64)));
    sub_obj.insert(
        "root_arm_id".into(),
        JsonValue::String(ARM_R3_GEN0_FROZEN_24L.into()),
    );
    sub_obj.insert("root_sha256".into(), JsonValue::String("c".repeat(64)));
    sub_obj.insert("arms".into(), JsonValue::Array(arms_json));

    let sub_path = tmp.join("submission.json");
    fs::write(&sub_path, to_pretty_string(&JsonValue::Object(sub_obj))).unwrap();

    let g1 = Command::new(bin)
        .args([
            "grade-stacked-egglog-rsi-v3-submission",
            "--submission",
            sub_path.to_str().unwrap(),
            "--lockbox-ledger",
            pop_dir.join("lockbox_ledger.json").to_str().unwrap(),
            "--population-dir",
            pop_dir.to_str().unwrap(),
            "--sealed-dir",
            sealed_dir.to_str().unwrap(),
            "--timestamp",
            "2026-11-29T17:00:00Z",
            "--out",
            grade1_dir.to_str().unwrap(),
        ])
        .output()
        .expect("grade1");
    assert!(
        g1.status.success(),
        "grade1 failed: {}",
        String::from_utf8_lossy(&g1.stderr)
    );
    assert!(grade1_dir.join("COMPLETE").is_file());
    let verdict_bytes = fs::read(grade1_dir.join("aggregate_verdict.json")).unwrap();
    let verdict = parse_bounded_bytes(&verdict_bytes, ParseLimits::default()).unwrap();
    assert_eq!(
        verdict.req_field("decision").unwrap().as_str(),
        Some("ADVANCE_STACKED_MULTI_GEN")
    );
    assert_eq!(
        verdict
            .req_field("monotone_gen0_lt_gen1_lt_gen2")
            .unwrap()
            .as_bool(),
        Some(true)
    );
    assert_eq!(
        verdict
            .req_field("public_checks_per_task")
            .unwrap()
            .as_u64(),
        Some(5)
    );

    let g2 = Command::new(bin)
        .args([
            "grade-stacked-egglog-rsi-v3-submission",
            "--submission",
            sub_path.to_str().unwrap(),
            "--lockbox-ledger",
            pop_dir.join("lockbox_ledger.json").to_str().unwrap(),
            "--population-dir",
            pop_dir.to_str().unwrap(),
            "--sealed-dir",
            sealed_dir.to_str().unwrap(),
            "--timestamp",
            "2026-11-29T17:01:00Z",
            "--out",
            grade2_dir.to_str().unwrap(),
        ])
        .output()
        .expect("grade2");
    assert_eq!(g2.status.code(), Some(1));
    assert!(!grade2_dir.exists());

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn lockbox_v3_in_memory_forged_claim_blocks_advance() {
    let gen = generate_stacked_egglog_rsi_v3_lockbox(STACKED_EGGLOG_RSI_LOCKBOX_V3_ID).unwrap();
    let sealed_str = to_pretty_string(&gen.sealed_contracts_json);
    let contracts =
        parse_stacked_egglog_rsi_v3_sealed_contracts(sealed_str.as_bytes(), ParseLimits::default())
            .unwrap();

    let mut arms_json = Vec::new();
    for arm_id in REQUIRED_ARM_IDS_V3 {
        let mut resps = Vec::new();
        for (i, c) in contracts.iter().enumerate() {
            let forged_one = arm_id == ARM_R3_GEN1_EGGLOG_M3_E1 && i == 0;
            let pass = !forged_one && arm_id != ARM_R3_GEN0_FROZEN_24L;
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
            rm.insert("answer".into(), JsonValue::Int(0));
            rm.insert("claimed_pass".into(), JsonValue::Bool(pass || forged_one));
            rm.insert("wall_ms".into(), JsonValue::Float(50.0));
            rm.insert("llm_calls".into(), JsonValue::Uint(1));
            rm.insert("qwen3_escalated".into(), JsonValue::Bool(false));
            rm.insert("egglog_raw_bc_instrs".into(), JsonValue::Uint(10));
            rm.insert("egglog_opt_bc_instrs".into(), JsonValue::Uint(8));
            resps.push(JsonValue::Object(rm));
        }
        let mut am = BTreeMap::new();
        am.insert("arm_id".into(), JsonValue::String(arm_id.into()));
        am.insert("state_sha256".into(), JsonValue::String("a".repeat(64)));
        am.insert("optimizer_updates".into(), JsonValue::Uint(3));
        am.insert("teacher_calls".into(), JsonValue::Uint(0));
        am.insert("retention_pass".into(), JsonValue::Uint(12));
        am.insert("retention_total".into(), JsonValue::Uint(12));
        am.insert("responses".into(), JsonValue::Array(resps));
        arms_json.push(JsonValue::Object(am));
    }

    let mut sub_obj = BTreeMap::new();
    sub_obj.insert(
        "schema_version".into(),
        JsonValue::String(STACKED_EGGLOG_RSI_V3_SUBMISSION_SCHEMA.into()),
    );
    sub_obj.insert(
        "lockbox_id".into(),
        JsonValue::String(STACKED_EGGLOG_RSI_LOCKBOX_V3_ID.into()),
    );
    sub_obj.insert("attempt_id".into(), JsonValue::String("forged-test".into()));
    sub_obj.insert("model_label".into(), JsonValue::String("RWKV7".into()));
    sub_obj.insert("qwen3_label".into(), JsonValue::String("Qwen3".into()));
    sub_obj.insert("device_name".into(), JsonValue::String("GB10".into()));
    sub_obj.insert(
        "candidate_arm_id".into(),
        JsonValue::String(ARM_R3_GEN2_STACKED_EGGLOG_M3_E2.into()),
    );
    sub_obj.insert("candidate_sha256".into(), JsonValue::String("b".repeat(64)));
    sub_obj.insert(
        "root_arm_id".into(),
        JsonValue::String(ARM_R3_GEN0_FROZEN_24L.into()),
    );
    sub_obj.insert("root_sha256".into(), JsonValue::String("c".repeat(64)));
    sub_obj.insert("arms".into(), JsonValue::Array(arms_json));

    let sub_str = to_pretty_string(&JsonValue::Object(sub_obj));
    let sub =
        parse_stacked_egglog_rsi_v3_submission(sub_str.as_bytes(), ParseLimits::default()).unwrap();
    let graded = grade_stacked_egglog_rsi_v3_submission(
        &gen.manifest,
        &contracts,
        &sub,
        &"d".repeat(64),
        &gen.initial_ledger,
        "2026-11-29T17:00:00Z",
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
    assert_eq!(
        graded
            .aggregate_verdict_json
            .req_field("decision")
            .unwrap()
            .as_str(),
        Some("NO_ADVANCE")
    );
}

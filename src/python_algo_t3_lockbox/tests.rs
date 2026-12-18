use super::*;
use crate::json::to_pretty_string;
use crate::python_algo_lockbox::{PyAlgoErrorCode, PyAlgoResponse, PyAlgoSubmissionArm};
use crate::python_algo_t2_lockbox::generate_python_algo_t2_lockbox;
use crate::sha256::sha256_hex;

// ---------------------------------------------------------------------------
// Independent brute-force oracles (deliberately written differently from the reference)
// ---------------------------------------------------------------------------

fn brute_gf256_mul(x: u8, y: u8, poly: u16) -> u8 {
    let mut prod: u16 = 0;
    for bit in 0..8 {
        if ((y >> bit) & 1) != 0 {
            prod ^= (x as u16) << bit;
        }
    }
    for deg in (8..=14).rev() {
        if ((prod >> deg) & 1) != 0 {
            prod ^= poly << (deg - 8);
        }
    }
    prod as u8
}

fn rotl_bits(x: u64, width: u32, r: u32) -> u64 {
    let mask: u128 = (1u128 << width) - 1;
    let r = r % width;
    let x = x as u128 & mask;
    (((x << r) | (x >> ((width - r) % width))) & mask) as u64
}

fn brute_bitpack_keysched(a: u64, b: u64, p: &BitpackKeyschedParams) -> u64 {
    let mut state = a ^ b;
    let mut key = b;
    let mut acc = 0u64;
    for r in 0..p.rounds {
        let lo = state & 0xFFFF_FFFF;
        let hi = state >> 32;
        let f_mix = rotl_bits(
            hi ^ (((r as u64 + 1) * p.feistel_c as u64) & 0xFFFF_FFFF),
            32,
            p.feistel_rot,
        );
        state = (hi << 32) | ((lo ^ f_mix) & 0xFFFF_FFFF);
        let mut s = [0u64; 8];
        for (i, slot) in s.iter_mut().enumerate() {
            let byte = ((state >> (8 * i)) & 0xFF) as u8;
            let salt = (p.xor_salt as u64 + i as u64 * p.lane_step as u64 + r as u64 * 17) & 0xFF;
            *slot = brute_gf256_mul(byte, p.mul_c, p.poly) as u64 ^ salt;
        }
        let pop = (0..64).filter(|&bit| ((state >> bit) & 1) == 1).count() as u64;
        let chk = (s.iter().sum::<u64>() ^ (pop * p.chk_mul as u64 + r as u64)) & 0xFF;
        let mut m = [0u64; 8];
        for i in 0..8 {
            m[i] =
                (s[i] + s[(i + p.shift_d) % 8] + ((chk >> (i & 3)) & 0xF) * p.bias as u64) & 0xFF;
        }
        if r % 2 == 1 {
            let mut out = [0u64; 8];
            for i in 0..8 {
                let v = m[7 - i];
                out[i] = ((v >> 4) | ((v & 0xF) << 4)) & 0xFF;
            }
            m = out;
        } else {
            let k = p.fold_rot as u64;
            let mut out = [0u64; 8];
            for i in 0..8 {
                let nx = m[(i + 1) % 8];
                out[i] = (m[i] ^ (((nx >> k) | (nx << (8 - k))) & 0xFF)) & 0xFF;
            }
            m = out;
        }
        let mut packed = 0u64;
        for (i, &byte) in m.iter().enumerate() {
            packed |= byte << (8 * i);
        }
        state = rotl_bits(packed, 64, p.rot_r) ^ rotl_bits(key, 64, (r as u32 * 7) % 64);
        acc ^= rotl_bits(state, 64, (r as u32 * 11 + p.acc_rot) % 64);
        key = rotl_bits(key, 64, p.key_rot) ^ acc ^ state;
    }
    state ^ acc ^ key
}

/// Bellman-Ford over the full `(vertex, remainder, heat)` product state space.
fn brute_parity_heat(n: usize, edges: &[(usize, usize, i64)], p: &ParityHeatParams) -> i64 {
    if n == 0 {
        return -1;
    }
    const INF: i64 = i64::MAX / 4;
    let mut dist = vec![vec![vec![INF; 3]; p.mod_k]; n];
    dist[0][0][0] = p.start_fee;
    for _ in 0..(n * p.mod_k * 3 + 1) {
        let mut changed = false;
        for &(u, v, w) in edges {
            for r in 0..p.mod_k {
                for c in 0..3usize {
                    if dist[u][r][c] >= INF {
                        continue;
                    }
                    let base =
                        w * p.w_mult + p.edge_bias + r as i64 * p.rem_pen + c as i64 * p.heat_pen;
                    let (cost, nc) = if w >= p.hot_thresh {
                        if c == 2 {
                            continue;
                        }
                        (base, c + 1)
                    } else if c > 0 {
                        (std::cmp::max(1, base - p.cool_disc), c - 1)
                    } else {
                        (base, 0)
                    };
                    let nr = (r + 1) % p.mod_k;
                    if dist[u][r][c] + cost < dist[v][nr][nc] {
                        dist[v][nr][nc] = dist[u][r][c] + cost;
                        changed = true;
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    let mut best: Option<i64> = None;
    for rem in [p.rem_a, p.rem_b] {
        for c in 0..2usize {
            if dist[n - 1][rem][c] < INF {
                let cand = dist[n - 1][rem][c] + c as i64 * p.end_heat_pen;
                best = Some(best.map_or(cand, |b: i64| b.min(cand)));
            }
        }
    }
    best.unwrap_or(-1)
}

/// O(n^2 * len) subarray enumerator straight from the five-condition definition.
fn brute_sliding_triphase_pos(nums: &[i64], p: &SlidingTriphasePosParams) -> i64 {
    let w = [p.w0, p.w1, p.w2];
    let mut best: Option<i64> = None;
    for l in 0..nums.len() {
        for r in (l + p.min_len)..=nums.len().min(l + p.max_len) {
            let s = &nums[l..r];
            if s.iter().any(|&x| x.rem_euclid(p.ban_mod) == p.ban_rem) {
                continue;
            }
            if s.iter()
                .map(|&x| x + p.elem_bias)
                .sum::<i64>()
                .rem_euclid(p.mod_m)
                != p.target
            {
                continue;
            }
            if (s.iter().filter(|&&x| x & 1 == 1).count() % 2) as u8 != p.req_odd_par {
                continue;
            }
            if (s.iter().filter(|&&x| x > 0).count() % 2) as u8 != p.req_pos_par {
                continue;
            }
            let score = s.len() as i64 * p.len_w
                + s.iter()
                    .enumerate()
                    .map(|(j, &x)| x * w[j % 3])
                    .sum::<i64>();
            best = Some(best.map_or(score, |b: i64| b.max(score)));
        }
    }
    best.unwrap_or(-1)
}

/// Exhaustive pick/skip bitmask enumeration.
fn brute_dp_quad_triphase(nums: &[i64], p: &DpQuadTriphaseParams) -> i64 {
    if nums.is_empty() {
        return 0;
    }
    let b = [p.b0, p.b1, p.b2];
    let mut best = i64::MIN;
    'mask: for mask in 0u32..(1u32 << nums.len()) {
        let mut streak = 0i64;
        let mut score = 0i64;
        for (i, &x) in nums.iter().enumerate() {
            if (mask >> i) & 1 == 1 {
                streak += 1;
                if streak > p.max_run as i64 {
                    continue 'mask;
                }
                score += x
                    + p.pick_bias
                    + b[i % 3]
                    + (streak - 1) * p.run_bonus
                    + (streak - 1).pow(2) * p.quad_b;
            } else {
                streak = 0;
                score -= p.skip_pen;
            }
        }
        best = best.max(score + streak * p.end_b);
    }
    best
}

#[test]
fn cross_check_bitpack_keysched_against_bruteforce() {
    let mut rng = Rng64::from_domain("t3_test_bitpack_xcheck");
    for _ in 0..120 {
        let p = BitpackKeyschedParams::sample(&mut rng);
        assert!((5..=7).contains(&p.rounds));
        assert!(p.mul_c % 2 == 1 && p.feistel_c % 2 == 1 && p.chk_mul % 2 == 1);
        assert!((1..=15).contains(&p.bias));
        for (a, b) in [
            (0, 0),
            (u64::MAX, u64::MAX),
            (rng.next_u64(), rng.next_u64()),
        ] {
            assert_eq!(
                ref_bitpack_keysched(a, b, &p),
                brute_bitpack_keysched(a, b, &p),
                "{p:?}"
            );
        }
    }
}

#[test]
fn cross_check_parity_heat_against_bellman_ford() {
    let mut rng = Rng64::from_domain("t3_test_parity_xcheck");
    let mut reachable = 0usize;
    for _ in 0..200 {
        let p = ParityHeatParams::sample(&mut rng);
        assert_ne!(p.rem_a, p.rem_b);
        let (n, edges) = sample_heat_graph(&mut rng, 2, 10);
        let got = ref_parity_heat_dijkstra(n, &edges, &p);
        assert_eq!(
            got,
            brute_parity_heat(n, &edges, &p),
            "{p:?} n={n} edges={edges:?}"
        );
        reachable += usize::from(got != -1);
    }
    assert!(
        reachable > 50,
        "cross-check must exercise reachable graphs ({reachable})"
    );
}

#[test]
fn cross_check_sliding_triphase_pos_against_bruteforce() {
    let mut rng = Rng64::from_domain("t3_test_sliding_xcheck");
    let mut valid = 0usize;
    for i in 0..240 {
        let mut p = SlidingTriphasePosParams::sample(&mut rng);
        assert!((400..=1200).contains(&p.max_len));
        assert!(
            (5..=29).contains(&p.mod_m) && p.mod_m % 2 == 1,
            "mod_m must be odd: {p:?}"
        );
        // Half the cases shrink the window so the `max_len` bound actually binds.
        if i % 2 == 0 {
            p.max_len = p.min_len + rng.range_u64(0, 6) as usize;
            p.ban_mod = 41; // rarely-hit barrier so long segments survive
        }
        let n = rng.range_u64(0, 40) as usize;
        let nums: Vec<i64> = (0..n).map(|_| rng.range_i64(-20, 30)).collect();
        let got = ref_sliding_triphase_pos(&nums, &p);
        assert_eq!(
            got,
            brute_sliding_triphase_pos(&nums, &p),
            "{p:?} nums={nums:?}"
        );
        valid += usize::from(got != -1);
    }
    assert!(
        valid > 40,
        "cross-check must exercise valid subarrays ({valid})"
    );
}

#[test]
fn cross_check_dp_quad_triphase_against_exhaustive_bitmask() {
    let mut rng = Rng64::from_domain("t3_test_dp_xcheck");
    for _ in 0..200 {
        let p = DpQuadTriphaseParams::sample(&mut rng);
        let n = rng.range_u64(0, 13) as usize;
        let nums: Vec<i64> = (0..n).map(|_| rng.range_i64(-12, 20)).collect();
        assert_eq!(
            ref_dp_quad_triphase(&nums, &p),
            brute_dp_quad_triphase(&nums, &p),
            "{p:?} {nums:?}"
        );
    }
}

/// Same bounds the CLI grader uses for sealed contracts (six `n = 5000` stress inputs per sliding
/// task exceed the 4 MiB default).
fn sealed_limits() -> ParseLimits {
    ParseLimits {
        max_bytes: 64 * 1024 * 1024,
        max_depth: 32,
        max_total_nodes: 4_000_000,
        ..ParseLimits::default()
    }
}

fn parse_contracts(gen: &GeneratedPyAlgoT3Lockbox) -> Vec<SealedPyAlgoContract> {
    let sealed_str = to_pretty_string(&gen.sealed_contracts_json);
    parse_t3_sealed_contracts_bytes(sealed_str.as_bytes(), sealed_limits())
        .expect("parse sealed contracts")
}

/// Constant outputs of `rsi-lab`'s Tier-3 stubs plus generic anti-gaming constants.
fn stub_constants(fn_name: &str) -> [&'static str; 3] {
    match fn_name {
        "solve_bv64_bitpack_merge_lanes" | "solve_dp_forbid_run" => ["0", "-1", "-999999999"],
        "solve_parity_shortest_path" | "solve_sliding_subarray_mod" => ["-1", "0", "-999999999"],
        other => panic!("unexpected fn_name `{other}`"),
    }
}

fn check_lockbox_shape(cohorts: CohortCount) {
    let gen = generate_python_algo_t3_lockbox_with_cohorts(PYTHON_ALGO_T3_LOCKBOX_ID, cohorts)
        .expect("gen");
    let m = &gen.manifest;
    assert_eq!(m.cohort_count, cohorts.get());
    assert_eq!(m.total_episodes, cohorts.get() * 4);
    assert_eq!(m.total_hidden_tests, cohorts.get() * 64);
    assert_eq!(m.cohort_seeds.len(), cohorts.get());
    assert_eq!(m.seed_domain, PYTHON_ALGO_T3_SEED_DOMAIN);

    let pub_str = to_pretty_string(&gen.public_tasks_json);
    verify_python_algo_t3_public_zero_leak(pub_str.as_bytes(), Some(m), ParseLimits::default())
        .expect("zero-leak");
    assert!(
        !pub_str.contains("envlab_t3_"),
        "family ids must not leak into public export"
    );

    // Manifest JSON round-trips through the validating parser.
    let manifest_str = to_pretty_string(&m.to_json());
    let parsed = parse_python_algo_t3_manifest(manifest_str.as_bytes(), ParseLimits::default())
        .expect("manifest parse");
    assert_eq!(&parsed, m);

    let contracts = parse_contracts(&gen);
    assert_eq!(contracts.len(), m.total_episodes);
    let mut family_counts: BTreeMap<&str, usize> = BTreeMap::new();
    for c in &contracts {
        assert_eq!(c.public_checks.len(), PUBLIC_CHECKS_PER_TASK);
        assert_eq!(c.hidden_tests.len(), HIDDEN_TESTS_PER_TASK);
        *family_counts.entry(c.family.as_str()).or_insert(0) += 1;

        // 0% stub kill: every constant stub fails at least one public or hidden check.
        for stub in stub_constants(&c.fn_name) {
            let survives = c
                .public_checks
                .iter()
                .chain(&c.hidden_tests)
                .all(|tc| tc.expected == stub);
            assert!(!survives, "stub `{stub}` survives task {}", c.task_id);
            assert!(
                c.hidden_tests.iter().any(|tc| tc.expected != stub),
                "stub `{stub}` passes every hidden test of {}",
                c.task_id
            );
        }
        match c.family.as_str() {
            FAMILY_SLIDING_TRIPHASE_POS => {
                let stress = &c.hidden_tests[HIDDEN_TESTS_PER_TASK - SLIDING_STRESS_TESTS..];
                for tc in stress {
                    let len = tc.args[0].as_array().map_or(0, <[JsonValue]>::len);
                    assert_eq!(len, SLIDING_STRESS_LEN, "{} stress test length", c.task_id);
                }
                assert!(
                    stress.iter().any(|tc| tc.expected != "-1"),
                    "{} stress tests must be solvable",
                    c.task_id
                );
            }
            FAMILY_PARITY_HEAT_DIJKSTRA => {
                let reachable = c
                    .hidden_tests
                    .iter()
                    .filter(|tc| tc.expected != "-1")
                    .count();
                assert!(
                    reachable >= 6,
                    "{} has only {reachable} reachable hidden tests",
                    c.task_id
                );
                assert!(
                    c.public_checks.iter().all(|tc| tc.expected != "-1"),
                    "{} public checks must be reachable",
                    c.task_id
                );
            }
            FAMILY_BITPACK_KEYSCHED | FAMILY_DP_QUAD_TRIPHASE => {}
            other => panic!("unexpected family `{other}`"),
        }
    }
    assert_eq!(family_counts.len(), 4);
    for fam in ALL_T3_LOCKBOX_FAMILIES {
        assert_eq!(
            family_counts.get(fam),
            Some(&cohorts.get()),
            "family balance for {fam}"
        );
    }
}

#[test]
fn lockbox_shape_zero_leak_and_stub_kill_for_8_and_16_cohorts() {
    check_lockbox_shape(CohortCount::DEFAULT);
    check_lockbox_shape(CohortCount::new(16).expect("16"));
}

#[test]
fn lockbox_generation_determinism_and_seed_isolation() {
    let g1 = generate_python_algo_t3_lockbox(PYTHON_ALGO_T3_LOCKBOX_ID).expect("g1");
    let g2 = generate_python_algo_t3_lockbox_with_cohorts(
        PYTHON_ALGO_T3_LOCKBOX_ID,
        CohortCount::DEFAULT,
    )
    .expect("g2");
    let g3 = generate_python_algo_t3_lockbox("envlab-python-algo-t3-lockbox-v2").expect("g3");
    let t2 = generate_python_algo_t2_lockbox(PYTHON_ALGO_T3_LOCKBOX_ID).expect("t2");
    assert_eq!(g1.manifest, g2.manifest);
    assert_ne!(
        g1.manifest.public_tasks_sha256,
        g3.manifest.public_tasks_sha256
    );
    assert_ne!(
        g1.manifest.sealed_contracts_sha256,
        g3.manifest.sealed_contracts_sha256
    );
    // Independent seed domain: same lockbox id under Tier-2 yields disjoint cohort seeds.
    assert_ne!(g1.manifest.cohort_seeds, t2.manifest.cohort_seeds);

    // Per-task seeds depend only on (lockbox_id, task_id): 16-cohort lockbox extends the 8-cohort one.
    let g16 = generate_python_algo_t3_lockbox_with_cohorts(
        PYTHON_ALGO_T3_LOCKBOX_ID,
        CohortCount::new(16).expect("16"),
    )
    .expect("g16");
    let c8 = parse_contracts(&g1);
    let c16 = parse_contracts(&g16);
    assert_eq!(&c16[..c8.len()], &c8[..]);
    assert_eq!(
        &g16.manifest.cohort_seeds[..8],
        &g1.manifest.cohort_seeds[..]
    );
}

#[test]
fn manifest_parser_rejects_inconsistent_shapes_and_foreign_tier() {
    let gen = generate_python_algo_t3_lockbox(PYTHON_ALGO_T3_LOCKBOX_ID).expect("gen");
    let parse = |m: &PyAlgoT3Manifest| {
        parse_python_algo_t3_manifest(
            to_pretty_string(&m.to_json()).as_bytes(),
            ParseLimits::default(),
        )
    };
    let mut bad = gen.manifest.clone();
    bad.total_episodes = 64;
    assert!(parse(&bad).is_err());
    let mut bad = gen.manifest.clone();
    bad.cohort_count = 16;
    assert!(
        parse(&bad).is_err(),
        "cohort_seeds len must match cohort_count"
    );
    let mut bad = gen.manifest.clone();
    bad.cohort_count = 2;
    bad.total_episodes = 8;
    bad.total_hidden_tests = 128;
    bad.cohort_seeds.truncate(2);
    assert!(parse(&bad).is_err(), "cohort_count below MIN_COHORTS");
    let mut bad = gen.manifest.clone();
    bad.total_hidden_tests = 999;
    assert!(parse(&bad).is_err());

    // A Tier-2 manifest must not parse as Tier-3 and vice versa.
    let t2 = generate_python_algo_t2_lockbox(PYTHON_ALGO_T3_LOCKBOX_ID).expect("t2");
    assert!(parse(&t2.manifest).is_err());
    let t3_bytes = to_pretty_string(&gen.manifest.to_json());
    assert!(
        crate::python_algo_t2_lockbox::parse_python_algo_t2_manifest(
            t3_bytes.as_bytes(),
            ParseLimits::default()
        )
        .is_err()
    );

    // Public export claiming a different cohort count than the manifest is refused.
    let mut pub_json = gen.public_tasks_json.clone();
    if let JsonValue::Object(o) = &mut pub_json {
        o.insert("cohort_count".into(), JsonValue::Uint(16));
    }
    let err = verify_python_algo_t3_public_zero_leak(
        to_pretty_string(&pub_json).as_bytes(),
        Some(&gen.manifest),
        ParseLimits::default(),
    )
    .expect_err("cohort_count mismatch");
    assert!(err.contains("cohort_count"), "{err}");

    // Injecting a hidden answer into the public export is a zero-leak violation.
    let mut leaky = gen.public_tasks_json.clone();
    if let JsonValue::Object(o) = &mut leaky {
        if let Some(JsonValue::Array(tasks)) = o.get_mut("tasks") {
            if let Some(JsonValue::Object(t)) = tasks.first_mut() {
                t.insert(
                    "hidden_tests".into(),
                    JsonValue::Array(vec![JsonValue::Uint(1)]),
                );
            }
        }
    }
    let err = verify_python_algo_t3_public_zero_leak(
        to_pretty_string(&leaky).as_bytes(),
        Some(&gen.manifest),
        ParseLimits::default(),
    )
    .expect_err("leak");
    assert!(err.contains("E_LOCKBOX_ZERO_LEAK_VIOLATION"), "{err}");
}

fn grade_six_arms(cohorts: CohortCount) {
    let gen = generate_python_algo_t3_lockbox_with_cohorts(PYTHON_ALGO_T3_LOCKBOX_ID, cohorts)
        .expect("gen");
    let contracts = parse_contracts(&gen);
    let total = contracts.len();
    let half = total / 2;
    let arm_names = [
        "G0_raw",
        "G1",
        "G2",
        "frozen_G0",
        "placebo_wrong_route",
        "placebo_shuffled",
    ];
    let make_arm = |arm_id: &str| PyAlgoSubmissionArm {
        arm_id: arm_id.into(),
        model_sha256: format!("sha256:{arm_id}"),
        responses: contracts
            .iter()
            .map(|c| PyAlgoResponse {
                task_id: c.task_id.clone(),
                code: format!("def {}(*a): return 0", c.fn_name),
                claimed_pass: arm_id == "placebo_shuffled",
            })
            .collect(),
    };
    let sub = PyAlgoSubmission {
        lockbox_id: PYTHON_ALGO_T3_LOCKBOX_ID.into(),
        arms: arm_names.iter().map(|&a| make_arm(a)).collect(),
    };
    let mk = |pred: &dyn Fn(usize) -> bool| -> Vec<SinglePyEvalOutcome> {
        (0..total)
            .map(|i| {
                if pred(i) {
                    SinglePyEvalOutcome {
                        passed: true,
                        public_passed: true,
                        err_code: PyAlgoErrorCode::ENone,
                        hidden_passed_count: HIDDEN_TESTS_PER_TASK,
                    }
                } else {
                    SinglePyEvalOutcome {
                        passed: false,
                        public_passed: false,
                        err_code: PyAlgoErrorCode::EPyPublicFail,
                        hidden_passed_count: 0,
                    }
                }
            })
            .collect()
    };
    let mut outcomes = BTreeMap::new();
    outcomes.insert("G0_raw".to_string(), mk(&|_| false));
    outcomes.insert("G1".to_string(), mk(&|i| i < half));
    outcomes.insert("G2".to_string(), mk(&|_| true));
    outcomes.insert("frozen_G0".to_string(), mk(&|i| i < 8));
    outcomes.insert("placebo_wrong_route".to_string(), mk(&|i| i < 4));
    outcomes.insert("placebo_shuffled".to_string(), mk(&|i| i < 6));

    let bundle = grade_python_algo_t3_outcomes(
        &gen.manifest,
        &contracts,
        &sub,
        &outcomes,
        "sha256:t3-sub-1",
        &gen.initial_ledger,
        "2026-12-10T00:00:00Z",
    )
    .expect("6-arm grading");
    let v = bundle.aggregate_verdict_json.as_object().expect("verdict");
    assert_eq!(
        v.get("schema_version"),
        Some(&JsonValue::String(PYTHON_ALGO_T3_VERDICT_SCHEMA.into()))
    );
    assert_eq!(
        v.get("planned_episodes"),
        Some(&JsonValue::Uint(total as u64))
    );
    assert_eq!(
        v.get("total_hidden_tests"),
        Some(&JsonValue::Uint(cohorts.total_hidden_tests() as u64))
    );
    assert_eq!(
        v.get("total_forged_claims_all_arms"),
        Some(&JsonValue::Uint((total - 6) as u64))
    );
    let pairs = v
        .get("all_paired_comparisons")
        .and_then(JsonValue::as_array)
        .expect("pairs");
    assert_eq!(pairs.len(), 30);
    let labels: Vec<&str> = pairs
        .iter()
        .filter_map(|p| p.as_object()?.get("comparison")?.as_str())
        .collect();
    for a in arm_names {
        for b in arm_names {
            if a != b {
                assert!(
                    labels.contains(&format!("{a}_vs_{b}").as_str()),
                    "missing {a}_vs_{b}"
                );
            }
        }
    }
    let g2_vs_g0 = pairs
        .iter()
        .filter_map(JsonValue::as_object)
        .find(|o| o.get("comparison").and_then(JsonValue::as_str) == Some("G2_vs_G0_raw"))
        .expect("G2_vs_G0_raw");
    assert_eq!(
        g2_vs_g0.get("candidate_only_win"),
        Some(&JsonValue::Uint(total as u64))
    );
    assert_eq!(g2_vs_g0.get("baseline_only_win"), Some(&JsonValue::Uint(0)));

    // Digest covers all_paired_comparisons: recompute and verify tamper-evidence.
    let mut pre = v.clone();
    pre.remove("verdict_digest_sha256");
    assert_eq!(
        sha256_hex(to_pretty_string(&JsonValue::Object(pre.clone())).as_bytes()),
        bundle.verdict_digest_sha256
    );
    if let Some(JsonValue::Array(arr)) = pre.get_mut("all_paired_comparisons") {
        arr.pop();
    }
    assert_ne!(
        sha256_hex(to_pretty_string(&JsonValue::Object(pre)).as_bytes()),
        bundle.verdict_digest_sha256
    );

    // Zero per-task / family leakage.
    let serialized = to_pretty_string(&bundle.aggregate_verdict_json);
    for c in &contracts {
        assert!(!serialized.contains(&c.task_id));
    }
    assert!(!serialized.contains("envlab_t3_"));

    // 2nd replay is refused.
    let err = grade_python_algo_t3_outcomes(
        &gen.manifest,
        &contracts,
        &sub,
        &outcomes,
        "sha256:t3-sub-2",
        &bundle.updated_ledger,
        "2026-12-10T00:01:00Z",
    )
    .err()
    .expect("2nd replay refused");
    assert!(err.contains("E_LOCKBOX_REPLAY_REFUSED"), "{err}");
}

#[test]
fn six_arm_all_paired_digest_zero_leak_and_replay_refusal_8_cohorts() {
    grade_six_arms(CohortCount::DEFAULT);
}

#[test]
fn six_arm_all_paired_digest_zero_leak_and_replay_refusal_16_cohorts() {
    grade_six_arms(CohortCount::new(16).expect("16"));
}

#[test]
fn grading_rejects_single_arm_and_contract_shape_mismatch() {
    let gen = generate_python_algo_t3_lockbox(PYTHON_ALGO_T3_LOCKBOX_ID).expect("gen");
    let contracts = parse_contracts(&gen);
    let arm = PyAlgoSubmissionArm {
        arm_id: "solo".into(),
        model_sha256: "sha256:solo".into(),
        responses: contracts
            .iter()
            .map(|c| PyAlgoResponse {
                task_id: c.task_id.clone(),
                code: String::new(),
                claimed_pass: false,
            })
            .collect(),
    };
    let sub = PyAlgoSubmission {
        lockbox_id: PYTHON_ALGO_T3_LOCKBOX_ID.into(),
        arms: vec![arm],
    };
    let outcomes = BTreeMap::new();
    let err = grade_python_algo_t3_outcomes(
        &gen.manifest,
        &contracts,
        &sub,
        &outcomes,
        "sha256:x",
        &gen.initial_ledger,
        "2026-12-10T00:00:00Z",
    )
    .err()
    .expect("single arm refused");
    assert!(err.contains("at least 2 arms"), "{err}");

    let mut truncated = contracts.clone();
    truncated.pop();
    let err = grade_python_algo_t3_outcomes(
        &gen.manifest,
        &truncated,
        &sub,
        &outcomes,
        "sha256:x",
        &gen.initial_ledger,
        "2026-12-10T00:00:00Z",
    )
    .err()
    .expect("contract count mismatch refused");
    assert!(err.contains("total_episodes"), "{err}");

    let mut bad_cohort = contracts;
    bad_cohort[0].cohort_index = 99;
    let err = grade_python_algo_t3_outcomes(
        &gen.manifest,
        &bad_cohort,
        &sub,
        &outcomes,
        "sha256:x",
        &gen.initial_ledger,
        "2026-12-10T00:00:00Z",
    )
    .err()
    .expect("out-of-range cohort refused");
    assert!(err.contains("cohort_index"), "{err}");
}

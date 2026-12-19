use super::*;
use crate::json::to_pretty_string;
use crate::python_algo_lockbox::{PyAlgoErrorCode, PyAlgoResponse, PyAlgoSubmissionArm};
use crate::python_algo_t3_lockbox::generate_python_algo_t3_lockbox;
use crate::sha256::sha256_hex;

// ---------------------------------------------------------------------------
// Independent brute-force oracles (deliberately written differently from ref_*)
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

fn brute_rotr8(x: u64, k: u32) -> u64 {
    let k = (k & 7) as u64;
    let x = x & 0xFF;
    ((x >> k) | (x << (8 - k))) & 0xFF
}

fn brute_bitrev8(mut x: u64) -> u64 {
    let mut y = 0u64;
    for _ in 0..8 {
        y = (y << 1) | (x & 1);
        x >>= 1;
    }
    y
}

fn brute_bitpack_sbox_cbc(a: u64, b: u64, p: &BitpackSboxCbcParams) -> u64 {
    let mut state = a ^ b;
    let mut key = b;
    let mut acc = a.wrapping_add(b);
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
            let poly = if ((byte as usize ^ r) & 1) == 1 {
                p.poly_o
            } else {
                p.poly_e
            };
            let sq = brute_gf256_mul(byte, byte, poly);
            let salt = (p.xor_salt as u64 + i as u64 * p.lane_step as u64 + r as u64 * 23) & 0xFF;
            *slot = brute_gf256_mul(sq, p.mul_c, poly) as u64 ^ salt;
        }
        let pop = (0..64).filter(|&bit| ((state >> bit) & 1) == 1).count() as u64;
        let chk = (s.iter().sum::<u64>() ^ (pop * p.chk_mul as u64 + r as u64 * 3)) & 0xFF;

        let mut cbc = [0u64; 8];
        let mut prev = (p.iv_seed as u64 ^ (r as u64 * 37) ^ (key & 0xFF)) & 0xFF;
        for i in 0..8 {
            prev = ((s[i] ^ brute_rotr8(prev, p.cbc_rot))
                + ((chk >> (i & 3)) & 0xF) * p.bias as u64)
                & 0xFF;
            cbc[i] = prev;
        }

        let mut m = [0u64; 8];
        match r % 3 {
            0 => {
                for i in 0..8 {
                    m[i] = brute_bitrev8(cbc[i]);
                }
            }
            1 => {
                for i in 0..8 {
                    let v = cbc[7 - i];
                    m[i] = ((v >> 4) | ((v & 0xF) << 4)) & 0xFF;
                }
            }
            _ => {
                for i in 0..8 {
                    m[i] = (cbc[i] ^ brute_rotr8(cbc[(i + 1) % 8], p.fold_rot)) & 0xFF;
                }
            }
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

/// Bellman-Ford over the full `(vertex, remainder, heat, cooldown)` 4D product space.
fn brute_parity_heat_cooldown(
    n: usize,
    edges: &[(usize, usize, i64)],
    p: &ParityHeatCooldownParams,
) -> i64 {
    if n == 0 {
        return -1;
    }
    const INF: i64 = i64::MAX / 4;
    let mut dist = vec![vec![[[INF; 3]; 3]; p.mod_k]; n];
    dist[0][0][0][0] = p.start_fee;
    let max_iters = n * p.mod_k * 9 + 1;
    for _ in 0..max_iters {
        let mut changed = false;
        for &(u, v, w) in edges {
            for r in 0..p.mod_k {
                for c in 0..3usize {
                    for cd in 0..3usize {
                        let d = dist[u][r][c][cd];
                        if d >= INF {
                            continue;
                        }
                        let surge = if r == p.ban_rem_step && c == 1 {
                            p.phase_surge
                        } else {
                            0
                        };
                        let base = w * p.w_mult
                            + p.edge_bias
                            + r as i64 * p.rem_pen
                            + c as i64 * p.heat_pen
                            + cd as i64 * p.cd_pen
                            + surge;
                        let (cost, nc, ncd) = if w >= p.hot_thresh {
                            if c == 2 || cd == 2 {
                                continue;
                            }
                            let ncd = if w >= p.turbo_thresh {
                                2
                            } else {
                                cd.saturating_sub(1)
                            };
                            (base, c + 1, ncd)
                        } else if w <= p.cool_thresh {
                            let cost = if c > 0 {
                                std::cmp::max(1, base - p.cool_disc)
                            } else {
                                base
                            };
                            (cost, 0, cd.saturating_sub(1))
                        } else {
                            (base, c.saturating_sub(1), cd.saturating_sub(1))
                        };
                        let nr = (r + 1) % p.mod_k;
                        if d + cost < dist[v][nr][nc][ncd] {
                            dist[v][nr][nc][ncd] = d + cost;
                            changed = true;
                        }
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    let mut best = INF;
    for rem in [p.rem_a, p.rem_b] {
        for (c, slot) in dist[n - 1][rem].iter().enumerate() {
            let d = slot[0];
            if d < INF {
                best = best.min(d + c as i64 * p.end_heat_pen);
            }
        }
    }
    if best >= INF {
        -1
    } else {
        best
    }
}

/// Direct O(n^3) brute-force over all contiguous subarrays.
fn brute_sliding_quadphase_budget(nums: &[i64], p: &SlidingQuadphaseBudgetParams) -> i64 {
    let n = nums.len();
    let weights = [p.w0, p.w1, p.w2, p.w3];
    let mut best: Option<i64> = None;
    for l in 0..n {
        for r in (l + p.min_len)..=n.min(l + p.max_len) {
            let s = &nums[l..r];
            if s.iter().any(|&x| {
                let rm = x.rem_euclid(p.ban_mod);
                rm == p.ban_rem_a || rm == p.ban_rem_b
            }) {
                continue;
            }
            let sum_b: i64 = s.iter().map(|&x| x + p.elem_bias).sum();
            if sum_b.rem_euclid(p.mod_m) != p.target {
                continue;
            }
            let odd_c = s.iter().filter(|&&x| (x & 1) == 1).count();
            if (odd_c % 2) as u8 != p.req_odd_par {
                continue;
            }
            let pos_c = s.iter().filter(|&&x| x > 0).count();
            if (pos_c % 2) as u8 != p.req_pos_par {
                continue;
            }
            let m3_c = s.iter().filter(|&&x| x.rem_euclid(3) == 0).count();
            if (m3_c % 2) as u8 != p.req_m3_par {
                continue;
            }
            let wsum: i64 = s.iter().enumerate().map(|(j, &x)| x * weights[j % 4]).sum();
            let bonus = if s.len() % 2 == 0 {
                p.even_len_bonus
            } else {
                0
            };
            let score = s.len() as i64 * p.len_w + wsum + bonus;
            best = Some(best.map_or(score, |b| b.max(score)));
        }
    }
    best.unwrap_or(-1)
}

/// Exhaustive 2^n enumeration for small arrays.
fn brute_dp_mod_skip_quad(nums: &[i64], p: &DpModSkipQuadParams) -> i64 {
    let n = nums.len();
    if n == 0 {
        return 0;
    }
    let phase = [p.b0, p.b1, p.b2, p.b3];
    let mut best: Option<i64> = None;
    for mask in 0u64..(1u64 << n) {
        let mut score = 0i64;
        let mut r = 0usize;
        let mut total_k = 0usize;
        let mut prev_skip = false;
        let mut ok = true;
        for (i, &x) in nums.iter().enumerate() {
            if ((mask >> i) & 1) == 1 {
                r += 1;
                if r > p.max_run {
                    ok = false;
                    break;
                }
                total_k += 1;
                let k = r as i64 - 1;
                let mb = if total_k % p.mod_p == 0 {
                    p.mod_hit_bonus
                } else {
                    0
                };
                score += x + p.pick_bias + phase[i % 4] + k * p.run_bonus + k * k * p.quad_b + mb;
                prev_skip = false;
            } else {
                r = 0;
                score -= p.skip_pen;
                if prev_skip {
                    score -= p.consec_skip_extra;
                }
                prev_skip = true;
            }
        }
        if ok && total_k % p.mod_p == p.req_m {
            let final_score = score + r as i64 * p.end_b;
            best = Some(best.map_or(final_score, |b| b.max(final_score)));
        }
    }
    best.unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Oracle equivalence tests
// ---------------------------------------------------------------------------

#[test]
fn bitpack_sbox_cbc_matches_brute_oracle() {
    let mut rng = Rng64::from_domain("test_t4_bitpack_sbox_cbc");
    for _ in 0..24 {
        let p = BitpackSboxCbcParams::sample(&mut rng);
        for _ in 0..8 {
            let a = rng.next_u64();
            let b = rng.next_u64();
            assert_eq!(
                ref_bitpack_sbox_cbc(a, b, &p),
                brute_bitpack_sbox_cbc(a, b, &p)
            );
        }
    }
}

#[test]
fn parity_heat_cooldown_matches_bellman_ford() {
    let mut rng = Rng64::from_domain("test_t4_parity_heat_cooldown");
    for _ in 0..20 {
        let p = ParityHeatCooldownParams::sample(&mut rng);
        for _ in 0..6 {
            let (n, edges) = sample_t4_graph(&mut rng, 4, 9);
            assert_eq!(
                ref_parity_heat_cooldown(n, &edges, &p),
                brute_parity_heat_cooldown(n, &edges, &p)
            );
        }
        assert_eq!(
            ref_parity_heat_cooldown(1, &[], &p),
            brute_parity_heat_cooldown(1, &[], &p)
        );
    }
}

#[test]
fn sliding_quadphase_budget_matches_cubic_brute_oracle() {
    let mut rng = Rng64::from_domain("test_t4_sliding_quadphase_budget");
    for _ in 0..24 {
        let mut p = SlidingQuadphaseBudgetParams::sample(&mut rng);
        p.max_len = rng.range_u64(10, 22) as usize;
        for _ in 0..8 {
            let n = rng.range_u64(4, 34) as usize;
            let nums: Vec<i64> = (0..n).map(|_| rng.range_i64(-20, 30)).collect();
            assert_eq!(
                ref_sliding_quadphase_budget(&nums, &p),
                brute_sliding_quadphase_budget(&nums, &p)
            );
        }
    }
}

#[test]
fn dp_mod_skip_quad_matches_exhaustive_subset_oracle() {
    let mut rng = Rng64::from_domain("test_t4_dp_mod_skip_quad");
    for _ in 0..24 {
        let p = DpModSkipQuadParams::sample(&mut rng);
        for n in [0usize, 1, 5, 9, 13] {
            let nums: Vec<i64> = (0..n).map(|_| rng.range_i64(-15, 20)).collect();
            assert_eq!(
                ref_dp_mod_skip_quad(&nums, &p),
                brute_dp_mod_skip_quad(&nums, &p)
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Lockbox invariants: zero-leak, disjointness, constant-stub kill, single-use
// ---------------------------------------------------------------------------

#[test]
fn t4_lockbox_is_deterministic_zero_leak_disjoint_from_t3_and_kills_stubs() {
    let gen_a = generate_python_algo_t4_lockbox(PYTHON_ALGO_T4_LOCKBOX_ID)
        .expect("default T4 lockbox must generate");
    let gen_b = generate_python_algo_t4_lockbox(PYTHON_ALGO_T4_LOCKBOX_ID)
        .expect("T4 generation must be deterministic");
    assert_eq!(
        to_pretty_string(&gen_a.manifest.to_json()),
        to_pretty_string(&gen_b.manifest.to_json())
    );
    assert_eq!(gen_a.manifest.total_episodes, TOTAL_EPISODES);
    assert_eq!(gen_a.manifest.total_hidden_tests, TOTAL_HIDDEN_TESTS);

    let limits = ParseLimits::default();
    let sealed_limits = ParseLimits {
        max_bytes: 32 * 1024 * 1024,
        max_total_nodes: 2_000_000,
        ..ParseLimits::default()
    };
    let manifest_bytes = to_pretty_string(&gen_a.manifest.to_json()).into_bytes();
    let public_bytes = to_pretty_string(&gen_a.public_tasks_json).into_bytes();
    let sealed_bytes = to_pretty_string(&gen_a.sealed_contracts_json).into_bytes();

    let parsed_manifest =
        parse_python_algo_t4_manifest(&manifest_bytes, limits).expect("manifest parses");
    verify_python_algo_t4_public_zero_leak(&public_bytes, Some(&parsed_manifest), limits)
        .expect("public tasks must be zero-leak");
    let contracts = parse_t4_sealed_contracts_bytes(&sealed_bytes, sealed_limits)
        .expect("sealed contracts parse");
    assert_eq!(contracts.len(), TOTAL_EPISODES);

    // Every single task must kill both constant stubs ("0" and "-1").
    for c in &contracts {
        assert_eq!(c.hidden_tests.len(), HIDDEN_TESTS_PER_TASK);
        assert!(
            kills_constant_stubs(&c.hidden_tests),
            "task {} failed to kill constant stubs",
            c.task_id
        );
    }

    // Disjoint public payload from Tier-3 lockbox.
    let t3 = generate_python_algo_t3_lockbox("envlab-python-algo-t3-lockbox-v1")
        .expect("T3 lockbox generates");
    assert_ne!(
        sha256_hex(&public_bytes),
        sha256_hex(to_pretty_string(&t3.public_tasks_json).as_bytes())
    );
    let receipt = build_python_algo_t4_export_receipt(&parsed_manifest);
    assert_eq!(
        receipt.as_object().and_then(|o| o.get("schema_version")),
        Some(&JsonValue::String(
            PYTHON_ALGO_T4_EXPORT_RECEIPT_SCHEMA.to_string()
        ))
    );
}

#[test]
fn t4_lockbox_supports_custom_cohorts_and_refuses_second_replay() {
    let cohorts = CohortCount::new(4).expect("4 cohorts valid");
    let gen = generate_python_algo_t4_lockbox_with_cohorts("envlab-t4-custom-4", cohorts)
        .expect("4-cohort T4 lockbox generates");
    assert_eq!(gen.manifest.cohort_count, 4);
    assert_eq!(gen.manifest.total_episodes, 16);
    assert_eq!(gen.manifest.total_hidden_tests, 256);

    let sealed_limits = ParseLimits {
        max_bytes: 32 * 1024 * 1024,
        max_total_nodes: 2_000_000,
        ..ParseLimits::default()
    };
    let contracts = parse_t4_sealed_contracts_bytes(
        to_pretty_string(&gen.sealed_contracts_json).as_bytes(),
        sealed_limits,
    )
    .expect("sealed contracts parse");

    let mk_arm = |arm_id: &str| PyAlgoSubmissionArm {
        arm_id: arm_id.to_string(),
        model_sha256: format!("sha256:{arm_id}"),
        responses: contracts
            .iter()
            .map(|c| PyAlgoResponse {
                task_id: c.task_id.clone(),
                code: "def f(): return 0".to_string(),
                claimed_pass: false,
            })
            .collect(),
    };
    let submission = PyAlgoSubmission {
        lockbox_id: gen.manifest.lockbox_id.clone(),
        arms: vec![mk_arm("G0_raw"), mk_arm("G2")],
    };
    let mut outcomes = BTreeMap::new();
    outcomes.insert(
        "G0_raw".to_string(),
        contracts
            .iter()
            .map(|_| SinglePyEvalOutcome {
                passed: false,
                public_passed: false,
                err_code: PyAlgoErrorCode::EPyPublicFail,
                hidden_passed_count: 0,
            })
            .collect(),
    );
    outcomes.insert(
        "G2".to_string(),
        contracts
            .iter()
            .map(|_| SinglePyEvalOutcome {
                passed: true,
                public_passed: true,
                err_code: PyAlgoErrorCode::ENone,
                hidden_passed_count: HIDDEN_TESTS_PER_TASK,
            })
            .collect(),
    );

    let sub_sha = sha256_hex(b"synthetic-t4-submission");
    let graded = grade_python_algo_t4_outcomes(
        &gen.manifest,
        &contracts,
        &submission,
        &outcomes,
        &sub_sha,
        &gen.initial_ledger,
        "2026-12-11T04:00:00Z",
    )
    .expect("first grading must succeed");
    let verdict = graded
        .aggregate_verdict_json
        .as_object()
        .expect("verdict object");
    assert_eq!(
        verdict.get("schema_version"),
        Some(&JsonValue::String(PYTHON_ALGO_T4_VERDICT_SCHEMA.into()))
    );
    assert_eq!(verdict.get("planned_episodes"), Some(&JsonValue::Uint(16)));
    let pairs = verdict
        .get("all_paired_comparisons")
        .and_then(JsonValue::as_array)
        .expect("all_paired_comparisons");
    let g2_vs_g0 = pairs
        .iter()
        .filter_map(JsonValue::as_object)
        .find(|o| o.get("comparison").and_then(JsonValue::as_str) == Some("G2_vs_G0_raw"))
        .expect("G2_vs_G0_raw");
    assert_eq!(
        g2_vs_g0.get("candidate_only_win"),
        Some(&JsonValue::Uint(16))
    );
    assert_eq!(g2_vs_g0.get("baseline_only_win"), Some(&JsonValue::Uint(0)));

    // Zero per-task or family leakage in aggregate verdict JSON.
    let serialized = to_pretty_string(&graded.aggregate_verdict_json);
    for c in &contracts {
        assert!(!serialized.contains(&c.task_id));
    }
    assert!(!serialized.contains("envlab_t4_"));

    // Second replay against updated ledger MUST be refused.
    let err = grade_python_algo_t4_outcomes(
        &gen.manifest,
        &contracts,
        &submission,
        &outcomes,
        &sub_sha,
        &graded.updated_ledger,
        "2026-12-11T04:01:00Z",
    )
    .err()
    .expect("second replay must be refused");
    assert!(
        err.contains("E_LOCKBOX_REPLAY_REFUSED"),
        "expected E_LOCKBOX_REPLAY_REFUSED, got: {err}"
    );
}

#![forbid(unsafe_code)]

//! Independent single-use blind external lockbox (`envlab-python-algo-t4-lockbox-v1`)
//! for Path-A `K = 4` Tier-4 algorithmic synthesis evaluation (`Qwen4-RoutedSkill-RSI-v9`,
//! `--ladder t3_to_t4`).
//!
//! Pure Rust functional core, zero external dependencies, `#![forbid(unsafe_code)]`.
//! Subprocess Python 3 execution lives strictly in the imperative CLI shell (`src/main.rs`),
//! which passes pure per-task boolean/error outcomes into [`grade_python_algo_t4_outcomes`].
//! Manifest, generation, zero-leak export and multi-arm grading are shared with Tier-2 and Tier-3
//! through [`crate::python_algo_tiered`]; this module owns only the four Tier-4 families.
//!
//! Key invariants:
//! - **Independent Cryptographic Seed Domain (`seed_domain = "envlab_python_algo_t4_lockbox_v1"`):**
//!   4 Tier-4 families x `N` cohorts (`--cohorts N`, `4..=32`, default `8` = 32 blind tasks /
//!   `512` hidden tests/arm; `16` = 64 tasks / `1,024` hidden tests/arm), generated from
//!   SplitMix64 seeded via SHA-256 of `(seed_domain, lockbox_id, task_id, family_id)`, disjoint
//!   from Tier-2, Tier-3, and `rsi-lab`'s Python RNG.
//! - **Zero-Label Router Alignment:** each task keeps the exact function name, signature and
//!   self-contained specification phrasing of its `rsi-lab` Tier-4 family
//!   (`rs69_t4_bitpack_sbox_cbc`, `rs69_t4_parity_heat_cooldown`,
//!   `rs69_t4_sliding_quadphase_budget`, `rs69_t4_dp_mod_skip_quad`), so the `K = 4` TF-IDF
//!   router aligns all four clusters cleanly.
//! - **Strictly Stripped Public Export (`expected == {}`, `hidden_tests == []`).**
//! - **Multi-Arm Single-Use Grading (2..=16 arms in one pass)** with complete ordered
//!   `all_paired_comparisons` covered by `verdict_digest_sha256`, and `E_LOCKBOX_REPLAY_REFUSED`
//!   on any 2nd replay.

use crate::json::{JsonValue, ParseLimits};
use crate::python_algo_lockbox::{
    GradedPyAlgoBundle, PyAlgoSubmission, PyAlgoTestCase, SealedPyAlgoContract, SinglePyEvalOutcome,
};
use crate::python_algo_t2_lockbox::gf256_mul;
use crate::python_algo_tiered::{
    build_tiered_export_receipt, generate_tiered_lockbox, grade_tiered_outcomes,
    parse_tiered_sealed_contracts_bytes, verify_tiered_public_zero_leak, CohortCount,
    GeneratedTieredPyAlgoLockbox, GradeAttempt, Rng64, TieredFamily, TieredPyAlgoManifest,
    TieredSchemas, TieredTaskInstance,
};
use crate::rsi::LockboxLedger;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, VecDeque};

pub use crate::python_algo_tiered::{
    DEFAULT_COHORTS, EPISODES_PER_COHORT, HIDDEN_TESTS_PER_TASK, MAX_COHORTS, MIN_COHORTS,
    PUBLIC_CHECKS_PER_TASK,
};

pub const PYTHON_ALGO_T4_LOCKBOX_ID: &str = "envlab-python-algo-t4-lockbox-v1";
pub const PYTHON_ALGO_T4_SEED_DOMAIN: &str = "envlab_python_algo_t4_lockbox_v1";

pub const PYTHON_ALGO_T4_MANIFEST_SCHEMA: &str = "environment-lab.python-algo-t4-manifest.v1";
pub const PYTHON_ALGO_T4_PUBLIC_SCHEMA: &str = "environment-lab.python-algo-t4-public-tasks.v1";
pub const PYTHON_ALGO_T4_SEALED_SCHEMA: &str = "environment-lab.python-algo-t4-sealed-contracts.v1";
pub const PYTHON_ALGO_T4_EXPORT_RECEIPT_SCHEMA: &str =
    "environment-lab.python-algo-t4-export-receipt.v1";
pub const PYTHON_ALGO_T4_SUBMISSION_SCHEMA: &str = "environment-lab.python-algo-t4-submission.v1";
pub const PYTHON_ALGO_T4_VERDICT_SCHEMA: &str = "environment-lab.python-algo-t4-verdict.v1";
pub const PYTHON_ALGO_T4_RECEIPT_SCHEMA: &str = "environment-lab.python-algo-t4-receipt.v1";

/// Default (backward-compatible) cohort count; use [`CohortCount`] for other sizes.
pub const COHORT_COUNT: usize = DEFAULT_COHORTS;
pub const TOTAL_EPISODES: usize = COHORT_COUNT * EPISODES_PER_COHORT; // 32
pub const TOTAL_HIDDEN_TESTS: usize = TOTAL_EPISODES * HIDDEN_TESTS_PER_TASK; // 512

/// Length of the mandatory large sliding-window stress tests.
pub const SLIDING_STRESS_LEN: usize = 5000;
/// Six `n = 5000` stress inputs defeat `O(n * max_len)` brute force inside the 2 s sandbox
/// budget while leaving >50x margin for the `O(n)` reference.
pub const SLIDING_STRESS_TESTS: usize = 6;
const _: () = assert!(SLIDING_STRESS_TESTS + 2 < HIDDEN_TESTS_PER_TASK);

pub const FAMILY_BITPACK_SBOX_CBC: &str = "envlab_t4_bitpack_sbox_cbc";
pub const FAMILY_PARITY_HEAT_COOLDOWN: &str = "envlab_t4_parity_heat_cooldown";
pub const FAMILY_SLIDING_QUADPHASE_BUDGET: &str = "envlab_t4_sliding_quadphase_budget";
pub const FAMILY_DP_MOD_SKIP_QUAD: &str = "envlab_t4_dp_mod_skip_quad";

pub const ALL_T4_LOCKBOX_FAMILIES: [&str; 4] = [
    FAMILY_BITPACK_SBOX_CBC,
    FAMILY_PARITY_HEAT_COOLDOWN,
    FAMILY_SLIDING_QUADPHASE_BUDGET,
    FAMILY_DP_MOD_SKIP_QUAD,
];

/// Tier-4 schema/seed-domain identity consumed by the shared tiered core.
pub const PYTHON_ALGO_T4_SCHEMAS: TieredSchemas = TieredSchemas {
    tier_label: "python-algo-t4",
    title_label: "Python-Algo-T4",
    seed_domain: PYTHON_ALGO_T4_SEED_DOMAIN,
    task_id_prefix: "pyalgot4",
    manifest: PYTHON_ALGO_T4_MANIFEST_SCHEMA,
    public: PYTHON_ALGO_T4_PUBLIC_SCHEMA,
    sealed: PYTHON_ALGO_T4_SEALED_SCHEMA,
    export_receipt: PYTHON_ALGO_T4_EXPORT_RECEIPT_SCHEMA,
    verdict: PYTHON_ALGO_T4_VERDICT_SCHEMA,
    receipt: PYTHON_ALGO_T4_RECEIPT_SCHEMA,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum T4Family {
    BitpackSboxCbc,
    ParityHeatCooldown,
    SlidingQuadphaseBudget,
    DpModSkipQuad,
}

impl T4Family {
    pub const ALL: [Self; 4] = [
        Self::BitpackSboxCbc,
        Self::ParityHeatCooldown,
        Self::SlidingQuadphaseBudget,
        Self::DpModSkipQuad,
    ];

    pub const fn family_id(self) -> &'static str {
        match self {
            Self::BitpackSboxCbc => FAMILY_BITPACK_SBOX_CBC,
            Self::ParityHeatCooldown => FAMILY_PARITY_HEAT_COOLDOWN,
            Self::SlidingQuadphaseBudget => FAMILY_SLIDING_QUADPHASE_BUDGET,
            Self::DpModSkipQuad => FAMILY_DP_MOD_SKIP_QUAD,
        }
    }

    pub const fn fn_name(self) -> &'static str {
        match self {
            Self::BitpackSboxCbc => "solve_bv64_bitpack_merge_lanes",
            Self::ParityHeatCooldown => "solve_parity_shortest_path",
            Self::SlidingQuadphaseBudget => "solve_sliding_subarray_mod",
            Self::DpModSkipQuad => "solve_dp_forbid_run",
        }
    }

    pub const fn signature(self) -> &'static str {
        match self {
            Self::BitpackSboxCbc => "def solve_bv64_bitpack_merge_lanes(a: int, b: int) -> int:",
            Self::ParityHeatCooldown => {
                "def solve_parity_shortest_path(n: int, edges: list[tuple[int, int, int]]) -> int:"
            }
            Self::SlidingQuadphaseBudget => {
                "def solve_sliding_subarray_mod(nums: list[int]) -> int:"
            }
            Self::DpModSkipQuad => "def solve_dp_forbid_run(nums: list[int]) -> int:",
        }
    }
}

impl TieredFamily for T4Family {
    const ALL: [Self; EPISODES_PER_COHORT] = T4Family::ALL;

    fn family_id(self) -> &'static str {
        T4Family::family_id(self)
    }

    fn fn_name(self) -> &'static str {
        T4Family::fn_name(self)
    }

    fn signature(self) -> &'static str {
        T4Family::signature(self)
    }

    fn generate(self, rng: &mut Rng64) -> TieredTaskInstance {
        let mut instance = self.sample_instance(rng);
        for _ in 1..MAX_TASK_SAMPLING_ATTEMPTS {
            if kills_constant_stubs(&instance.hidden_tests) {
                break;
            }
            instance = self.sample_instance(rng);
        }
        instance
    }
}

/// Upper bound on per-task rejection-sampling attempts (deterministic, seed-derived).
const MAX_TASK_SAMPLING_ATTEMPTS: usize = 64;

/// Constant answers of `rsi-lab`'s Tier-4 stubs (`return 0` / `return -1`).
pub const T4_STUB_CONSTANTS: [&str; 2] = ["0", "-1"];

/// `true` iff every constant stub fails at least one hidden test.
fn kills_constant_stubs(hidden_tests: &[PyAlgoTestCase]) -> bool {
    T4_STUB_CONSTANTS
        .iter()
        .all(|stub| hidden_tests.iter().any(|tc| tc.expected != *stub))
}

impl T4Family {
    fn sample_instance(self, rng: &mut Rng64) -> TieredTaskInstance {
        let (prompt, (public_checks, hidden_tests)) = match self {
            Self::BitpackSboxCbc => {
                let p = BitpackSboxCbcParams::sample(rng);
                (p.spec_text(), gen_bitpack_sbox_cbc_cases(&p, rng))
            }
            Self::ParityHeatCooldown => {
                let p = ParityHeatCooldownParams::sample(rng);
                (p.spec_text(), gen_parity_heat_cooldown_cases(&p, rng))
            }
            Self::SlidingQuadphaseBudget => {
                let p = SlidingQuadphaseBudgetParams::sample(rng);
                (p.spec_text(), gen_sliding_quadphase_budget_cases(&p, rng))
            }
            Self::DpModSkipQuad => {
                let p = DpModSkipQuadParams::sample(rng);
                (p.spec_text(), gen_dp_mod_skip_quad_cases(&p, rng))
            }
        };
        TieredTaskInstance {
            prompt,
            public_checks,
            hidden_tests,
        }
    }
}

type CasePair = (Vec<PyAlgoTestCase>, Vec<PyAlgoTestCase>);

// ---------------------------------------------------------------------------
// Family 0: `envlab_t4_bitpack_sbox_cbc`
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BitpackSboxCbcParams {
    pub rounds: usize,
    pub poly_e: u16,
    pub poly_o: u16,
    pub mul_c: u8,
    pub xor_salt: u8,
    pub lane_step: u8,
    pub cbc_rot: u32,
    pub iv_seed: u8,
    pub rot_r: u32,
    pub bias: u8,
    pub acc_rot: u32,
    pub feistel_c: u32,
    pub feistel_rot: u32,
    pub fold_rot: u32,
    pub chk_mul: u32,
    pub key_rot: u32,
}

impl BitpackSboxCbcParams {
    fn sample(rng: &mut Rng64) -> Self {
        const POLYS_E: [u16; 2] = [0x11B, 0x11D];
        const POLYS_O: [u16; 2] = [0x12B, 0x14D];
        Self {
            rounds: rng.range_u64(5, 7) as usize,
            poly_e: POLYS_E[(rng.next_u64() as usize) % POLYS_E.len()],
            poly_o: POLYS_O[(rng.next_u64() as usize) % POLYS_O.len()],
            mul_c: ((rng.range_u64(5, 29) | 1) & 0xFF) as u8,
            xor_salt: rng.range_u64(1, 255) as u8,
            lane_step: rng.range_u64(5, 31) as u8,
            cbc_rot: rng.range_u64(1, 7) as u32,
            iv_seed: rng.range_u64(17, 241) as u8,
            rot_r: rng.range_u64(5, 59) as u32,
            bias: rng.range_u64(3, 19) as u8,
            acc_rot: rng.range_u64(7, 55) as u32,
            feistel_c: (rng.range_u64(19, 251) | 1) as u32,
            feistel_rot: rng.range_u64(3, 29) as u32,
            fold_rot: rng.range_u64(1, 7) as u32,
            chk_mul: (rng.range_u64(3, 17) | 1) as u32,
            key_rot: rng.range_u64(5, 57) as u32,
        }
    }

    fn spec_text(&self) -> String {
        let rounds = self.rounds;
        let last = self.rounds - 1;
        let Self {
            poly_e,
            poly_o,
            mul_c,
            xor_salt,
            lane_step,
            cbc_rot,
            iv_seed,
            rot_r,
            bias,
            acc_rot,
            feistel_c,
            feistel_rot,
            fold_rot,
            chk_mul,
            key_rot,
            ..
        } = *self;
        format!(
            "Given 64-bit unsigned integers `a` and `b`, initialize `state = (a ^ b) & 0xFFFFFFFFFFFFFFFF`, \
`key = b & 0xFFFFFFFFFFFFFFFF`, `acc = (a + b) & 0xFFFFFFFFFFFFFFFF`, \
and run `{rounds}` rounds (`r = 0 .. {last}`) of the following 8-lane (byte `i` at bits `8*i .. 8*i+7`) transform:\n\
1. Apply a 32-bit Feistel cross-half mix to `state`: let `lo = state & 0xFFFFFFFF`, `hi = (state >> 32) & 0xFFFFFFFF`, \
`f_mix = rotl32(hi ^ (((r + 1) * {feistel_c}) & 0xFFFFFFFF), {feistel_rot})`, and set `state = ((hi << 32) | ((lo ^ f_mix) & 0xFFFFFFFF)) & 0xFFFFFFFFFFFFFFFF`.\n\
2. Extract 8 bytes `L[i] = (state >> (8*i)) & 0xFF`. For each lane `i`, choose reduction polynomial \
`p = 0x{poly_o:x}` if `((L[i] ^ r) & 1) == 1` else `0x{poly_e:x}`, square `sq = gf256_mul(L[i], L[i], p)`, \
and set `S[i] = gf256_mul(sq, {mul_c}, p) ^ (({xor_salt} + i * {lane_step} + r * 23) & 0xFF)`.\n\
3. Compute `chk = (sum(S) ^ (state.bit_count() * {chk_mul} + r * 3)) & 0xFF` (using `state` after step 1). \
Run sequential CBC lane chaining with initial `prev = ({iv_seed} ^ (r * 37) ^ (key & 0xFF)) & 0xFF`: for `i = 0..7` in order, \
set `prev = ((S[i] ^ rotr8(prev, {cbc_rot})) + ((chk >> (i & 3)) & 0xF) * {bias}) & 0xFF` and `C[i] = prev`.\n\
4. Permute `C` according to `r % 3`: \
if `r % 3 == 0`, reverse the 8 bits of each byte `M[i] = bitrev8(C[i])`; \
if `r % 3 == 1`, reverse the 8-byte list `C` and swap upper/lower 4-bit nibbles `((m >> 4) | ((m & 0xF) << 4))`; \
if `r % 3 == 2`, simultaneously set `M[i] = (C[i] ^ rotr8(C[(i + 1) % 8], {fold_rot})) & 0xFF`.\n\
5. Pack `M[0..7]` into 64-bit unsigned `packed`, update `state = rotl64(packed, {rot_r}) ^ rotl64(key, (r * 7) % 64)`, \
accumulate `acc = (acc ^ rotl64(state, (r * 11 + {acc_rot}) % 64)) & 0xFFFFFFFFFFFFFFFF`, \
and evolve `key = (rotl64(key, {key_rot}) ^ acc ^ state) & 0xFFFFFFFFFFFFFFFF`.\n\
Return the final 64-bit unsigned `(state ^ acc ^ key) & 0xFFFFFFFFFFFFFFFF`."
        )
    }
}

pub fn ref_bitpack_sbox_cbc(a: u64, b: u64, p: &BitpackSboxCbcParams) -> u64 {
    let mut state = a ^ b;
    let mut key = b;
    let mut acc = a.wrapping_add(b);
    for r in 0..p.rounds {
        // 1. Feistel cross-half mix.
        let lo = (state & 0xFFFF_FFFF) as u32;
        let hi = (state >> 32) as u32;
        let round_c = ((r as u64 + 1).wrapping_mul(p.feistel_c as u64) & 0xFFFF_FFFF) as u32;
        let f_mix = (hi ^ round_c).rotate_left(p.feistel_rot & 31);
        state = ((hi as u64) << 32) | ((lo ^ f_mix) as u64);

        // 2. Dual-poly GF(2^8) squaring S-box.
        let mut sub = [0u8; 8];
        for (i, s) in sub.iter_mut().enumerate() {
            let lane = ((state >> (8 * i)) & 0xFF) as u8;
            let poly = if ((lane as usize ^ r) & 1) == 1 {
                p.poly_o
            } else {
                p.poly_e
            };
            let sq = gf256_mul(lane, lane, poly);
            let salt = ((p.xor_salt as usize + i * p.lane_step as usize + r * 23) & 0xFF) as u8;
            *s = gf256_mul(sq, p.mul_c, poly) ^ salt;
        }

        // 3. Checksum + sequential CBC lane chaining.
        let sum_s: u64 = sub.iter().map(|&s| s as u64).sum();
        let chk =
            ((sum_s ^ (state.count_ones() as u64 * p.chk_mul as u64 + r as u64 * 3)) & 0xFF) as u8;
        let mut cbc = [0u8; 8];
        let mut prev = ((p.iv_seed as usize ^ (r * 37) ^ ((key & 0xFF) as usize)) & 0xFF) as u8;
        for (i, slot) in cbc.iter_mut().enumerate() {
            let chk_nib = ((chk >> (i & 3)) & 0xF) as u32;
            let xored = (sub[i] ^ prev.rotate_right(p.cbc_rot & 7)) as u32;
            prev = ((xored + chk_nib * p.bias as u32) & 0xFF) as u8;
            *slot = prev;
        }

        // 4. 3-branch permutation.
        let mut mixed = [0u8; 8];
        match r % 3 {
            0 => {
                for (i, m) in mixed.iter_mut().enumerate() {
                    *m = cbc[i].reverse_bits();
                }
            }
            1 => {
                for (i, m) in mixed.iter_mut().enumerate() {
                    *m = cbc[7 - i].rotate_left(4);
                }
            }
            _ => {
                for (i, m) in mixed.iter_mut().enumerate() {
                    *m = cbc[i] ^ cbc[(i + 1) % 8].rotate_right(p.fold_rot & 7);
                }
            }
        }

        // 5. Pack, keyed rotate, accumulate, evolve key schedule.
        let packed = u64::from_le_bytes(mixed);
        state = packed.rotate_left(p.rot_r & 63) ^ key.rotate_left(((r * 7) % 64) as u32);
        acc ^= state.rotate_left(((r * 11 + p.acc_rot as usize) % 64) as u32);
        key = key.rotate_left(p.key_rot & 63) ^ acc ^ state;
    }
    state ^ acc ^ key
}

fn gen_bitpack_sbox_cbc_cases(p: &BitpackSboxCbcParams, rng: &mut Rng64) -> CasePair {
    let make_tc = |a: u64, b: u64| -> PyAlgoTestCase {
        PyAlgoTestCase {
            args: vec![JsonValue::Uint(a), JsonValue::Uint(b)],
            expected: ref_bitpack_sbox_cbc(a, b, p).to_string(),
        }
    };
    let mut public_checks = Vec::with_capacity(PUBLIC_CHECKS_PER_TASK);
    for _ in 0..PUBLIC_CHECKS_PER_TASK {
        let a = rng.next_u64();
        let b = rng.next_u64();
        public_checks.push(make_tc(a, b));
    }
    let mut hidden_tests = Vec::with_capacity(HIDDEN_TESTS_PER_TASK);
    for (a, b) in [
        (0, 0),
        (u64::MAX, 0),
        (0, u64::MAX),
        (0xFEDC_BA98_7654_3210, 0x0123_4567_89AB_CDEF),
    ] {
        hidden_tests.push(make_tc(a, b));
    }
    while hidden_tests.len() < HIDDEN_TESTS_PER_TASK {
        let a = rng.next_u64();
        let b = rng.next_u64();
        hidden_tests.push(make_tc(a, b));
    }
    (public_checks, hidden_tests)
}

// ---------------------------------------------------------------------------
// Family 1: `envlab_t4_parity_heat_cooldown`
// ---------------------------------------------------------------------------

/// Heat levels `c in {0, 1, 2}` and turbo-cooldown levels `cd in {0, 1, 2}`.
const HEAT_LEVELS: usize = 3;
const COOLDOWN_LEVELS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParityHeatCooldownParams {
    pub mod_k: usize,
    pub rem_a: usize,
    pub rem_b: usize,
    pub ban_rem_step: usize,
    pub edge_bias: i64,
    pub w_mult: i64,
    pub rem_pen: i64,
    pub start_fee: i64,
    pub cool_thresh: i64,
    pub hot_thresh: i64,
    pub turbo_thresh: i64,
    pub heat_pen: i64,
    pub cd_pen: i64,
    pub cool_disc: i64,
    pub phase_surge: i64,
    pub end_heat_pen: i64,
}

impl ParityHeatCooldownParams {
    fn sample(rng: &mut Rng64) -> Self {
        let mod_k = rng.range_u64(4, 6) as usize;
        let rem_a = rng.range_u64(0, (mod_k - 1) as u64) as usize;
        let rem_b = (rem_a + rng.range_u64(1, (mod_k - 1) as u64) as usize) % mod_k;
        let ban_rem_step = rng.range_u64(0, (mod_k - 1) as u64) as usize;
        Self {
            mod_k,
            rem_a,
            rem_b,
            ban_rem_step,
            edge_bias: rng.range_i64(6, 22),
            w_mult: rng.range_i64(2, 6),
            rem_pen: rng.range_i64(2, 11),
            start_fee: rng.range_i64(2, 28),
            cool_thresh: rng.range_i64(3, 5),
            hot_thresh: rng.range_i64(8, 10),
            turbo_thresh: rng.range_i64(12, 14),
            heat_pen: rng.range_i64(5, 16),
            cd_pen: rng.range_i64(4, 14),
            cool_disc: rng.range_i64(3, 12),
            phase_surge: rng.range_i64(7, 21),
            end_heat_pen: rng.range_i64(8, 24),
        }
    }

    fn spec_text(&self) -> String {
        let Self {
            mod_k,
            rem_a,
            rem_b,
            ban_rem_step,
            edge_bias,
            w_mult,
            rem_pen,
            start_fee,
            cool_thresh,
            hot_thresh,
            turbo_thresh,
            heat_pen,
            cd_pen,
            cool_disc,
            phase_surge,
            end_heat_pen,
        } = *self;
        format!(
            "Given a directed graph on `n` vertices `0..n-1` with weighted edges `(u, v, w)`, \
you start at node `0` with entry fee `{start_fee}`, heat `c = 0` (`c in {{0, 1, 2}}`), and turbo-cooldown `cd = 0` (`cd in {{0, 1, 2}}`). \
When departing a vertex after `t` prior edges (`r = t % {mod_k}`) at state `(c, cd)`, let \
`step_pen = r * {rem_pen} + c * {heat_pen} + cd * {cd_pen} + ({phase_surge} if (r == {ban_rem_step} and c == 1) else 0)` and `base = w * {w_mult} + {edge_bias} + step_pen`:\n\
- Heavy edge (`w >= {hot_thresh}`): FORBIDDEN if `c == 2` OR `cd == 2`; otherwise cost is `base`, `nc = c + 1`, and `ncd = 2` if `w >= {turbo_thresh}` else `max(0, cd - 1)`.\n\
- Deep-cool edge (`w <= {cool_thresh}`): resets `nc = 0`, `ncd = max(0, cd - 1)`, and costs `max(1, base - {cool_disc})` if `c > 0`, else `base`.\n\
- Medium edge (`{cool_thresh} < w < {hot_thresh}`): `nc = max(0, c - 1)`, `ncd = max(0, cd - 1)`, and costs `base`.\n\
Find the minimum total cost of a walk from `0` to `n-1` whose total edge count is congruent to `{rem_a}` OR `{rem_b} (mod {mod_k})`, \
finishes with `c <= 1` AND `cd == 0`, adding terminal surcharge `c * {end_heat_pen}`. Return `-1` if unreachable."
        )
    }

    /// Cost and next `(heat, cooldown)` state when departing `(r, c, cd)` along an edge of weight `w`.
    fn transition(&self, r: usize, c: usize, cd: usize, w: i64) -> Option<(i64, usize, usize)> {
        let mut step_pen =
            r as i64 * self.rem_pen + c as i64 * self.heat_pen + cd as i64 * self.cd_pen;
        if r == self.ban_rem_step && c == 1 {
            step_pen += self.phase_surge;
        }
        let base = w * self.w_mult + self.edge_bias + step_pen;
        if w >= self.hot_thresh {
            if c == HEAT_LEVELS - 1 || cd == COOLDOWN_LEVELS - 1 {
                None
            } else {
                let ncd = if w >= self.turbo_thresh {
                    COOLDOWN_LEVELS - 1
                } else {
                    cd.saturating_sub(1)
                };
                Some((base, c + 1, ncd))
            }
        } else if w <= self.cool_thresh {
            let cost = if c > 0 {
                (base - self.cool_disc).max(1)
            } else {
                base
            };
            Some((cost, 0, cd.saturating_sub(1)))
        } else {
            Some((base, c.saturating_sub(1), cd.saturating_sub(1)))
        }
    }
}

pub fn ref_parity_heat_cooldown(
    n: usize,
    edges: &[(usize, usize, i64)],
    p: &ParityHeatCooldownParams,
) -> i64 {
    if n == 0 || p.mod_k == 0 {
        return -1;
    }
    let mut adj: Vec<Vec<(usize, i64)>> = vec![Vec::new(); n];
    for &(u, v, w) in edges {
        if u < n && v < n {
            adj[u].push((v, w));
        }
    }
    const INF: i64 = 1_000_000_000_000_000_000;
    let mut dist = vec![vec![[[INF; COOLDOWN_LEVELS]; HEAT_LEVELS]; p.mod_k]; n];
    dist[0][0][0][0] = p.start_fee;
    type HeapEntry = (i64, usize, usize, usize, usize);
    let mut pq: BinaryHeap<Reverse<HeapEntry>> = BinaryHeap::new();
    pq.push(Reverse((p.start_fee, 0, 0, 0, 0)));
    while let Some(Reverse((d, u, r, c, cd))) = pq.pop() {
        if d > dist[u][r][c][cd] {
            continue;
        }
        let nr = (r + 1) % p.mod_k;
        for &(v, w) in &adj[u] {
            let Some((cost, nc, ncd)) = p.transition(r, c, cd, w) else {
                continue;
            };
            let nd = d.saturating_add(cost);
            if nd < dist[v][nr][nc][ncd] {
                dist[v][nr][nc][ncd] = nd;
                pq.push(Reverse((nd, v, nr, nc, ncd)));
            }
        }
    }
    let mut ans = INF;
    for rem in [p.rem_a, p.rem_b] {
        for (c, slot) in dist[n - 1][rem].iter().enumerate() {
            let d = slot[0];
            if d < INF {
                ans = ans.min(d + c as i64 * p.end_heat_pen);
            }
        }
    }
    if ans >= INF {
        -1
    } else {
        ans
    }
}

fn sample_t4_graph(rng: &mut Rng64, min_n: u64, max_n: u64) -> (usize, Vec<(usize, usize, i64)>) {
    let n = rng.range_u64(min_n, max_n) as usize;
    let mut edges = Vec::new();
    for u in 0..n {
        let deg = rng.range_u64(2, 4) as usize;
        for _ in 0..deg {
            let v = rng.range_u64(0, (n - 1) as u64) as usize;
            if v != u {
                edges.push((u, v, rng.range_i64(1, 16)));
            }
        }
    }
    (n, edges)
}

fn sample_reachable_t4_graph(
    rng: &mut Rng64,
    p: &ParityHeatCooldownParams,
    min_n: u64,
    max_n: u64,
) -> (usize, Vec<(usize, usize, i64)>) {
    const MAX_ATTEMPTS: usize = 64;
    let mut graph = sample_t4_graph(rng, min_n, max_n);
    for _ in 1..MAX_ATTEMPTS {
        if ref_parity_heat_cooldown(graph.0, &graph.1, p) != -1 {
            break;
        }
        graph = sample_t4_graph(rng, min_n, max_n);
    }
    graph
}

fn gen_parity_heat_cooldown_cases(p: &ParityHeatCooldownParams, rng: &mut Rng64) -> CasePair {
    let make_tc = |n: usize, edges: Vec<(usize, usize, i64)>| -> PyAlgoTestCase {
        let ans = ref_parity_heat_cooldown(n, &edges, p);
        let e_json = edges
            .into_iter()
            .map(|(u, v, w)| {
                JsonValue::Array(vec![
                    JsonValue::Uint(u as u64),
                    JsonValue::Uint(v as u64),
                    JsonValue::Int(w),
                ])
            })
            .collect();
        PyAlgoTestCase {
            args: vec![JsonValue::Uint(n as u64), JsonValue::Array(e_json)],
            expected: ans.to_string(),
        }
    };

    let mut public_checks = Vec::with_capacity(PUBLIC_CHECKS_PER_TASK);
    for _ in 0..PUBLIC_CHECKS_PER_TASK {
        let (n, edges) = sample_reachable_t4_graph(rng, p, 7, 13);
        public_checks.push(make_tc(n, edges));
    }
    let mut hidden_tests = Vec::with_capacity(HIDDEN_TESTS_PER_TASK);
    // Disconnected target (unreachable -> -1).
    hidden_tests.push(make_tc(5, vec![(0, 1, 3), (1, 2, 14), (2, 0, 6)]));
    // Single-node graph (0-edge walk: start_fee iff 0 is an accepted remainder).
    hidden_tests.push(make_tc(1, Vec::new()));
    // Turbo-heavy + deep-cool interaction chain.
    let turbo = p.turbo_thresh + 1;
    let cool = p.cool_thresh.max(1);
    hidden_tests.push(make_tc(
        5,
        vec![
            (0, 1, turbo),
            (1, 2, turbo),
            (1, 3, cool),
            (3, 4, cool),
            (2, 4, cool),
            (4, 3, cool),
        ],
    ));
    for idx in 3..HIDDEN_TESTS_PER_TASK {
        let (lo, hi) = if idx >= 12 { (14, 24) } else { (7, 13) };
        let (n, edges) = if idx % 2 == 0 {
            sample_reachable_t4_graph(rng, p, lo, hi)
        } else {
            sample_t4_graph(rng, lo, hi)
        };
        hidden_tests.push(make_tc(n, edges));
    }
    (public_checks, hidden_tests)
}

// ---------------------------------------------------------------------------
// Family 2: `envlab_t4_sliding_quadphase_budget`
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlidingQuadphaseBudgetParams {
    pub mod_m: i64,
    pub target: i64,
    pub min_len: usize,
    pub max_len: usize,
    pub elem_bias: i64,
    pub req_odd_par: u8,
    pub req_pos_par: u8,
    pub req_m3_par: u8,
    pub len_w: i64,
    pub even_len_bonus: i64,
    pub w0: i64,
    pub w1: i64,
    pub w2: i64,
    pub w3: i64,
    pub ban_mod: i64,
    pub ban_rem_a: i64,
    pub ban_rem_b: i64,
}

impl SlidingQuadphaseBudgetParams {
    fn sample(rng: &mut Rng64) -> Self {
        // Odd moduli coprime to 3 avoid algebraic contradictions with odd/m3 parities.
        const MOD_CHOICES: [i64; 8] = [5, 7, 11, 13, 17, 19, 23, 25];
        let mod_m = MOD_CHOICES[(rng.next_u64() as usize) % MOD_CHOICES.len()];
        let target = rng.range_i64(0, mod_m - 1);
        let min_len = rng.range_u64(5, 9) as usize;
        let max_len = rng.range_u64(400, 1200) as usize;
        let elem_bias = rng.range_i64(-12, 20);
        let req_odd_par = rng.range_u64(0, 1) as u8;
        let req_pos_par = rng.range_u64(0, 1) as u8;
        let req_m3_par = rng.range_u64(0, 1) as u8;
        let len_w = rng.range_i64(3, 14);
        let even_len_bonus = rng.range_i64(7, 29);
        let w0 = rng.range_i64(2, 6);
        let w1 = rng.range_i64(-5, -1);
        let w2 = rng.range_i64(1, 5);
        let w3 = rng.range_i64(-4, -1);
        let ban_mod = rng.range_i64(19, 31);
        let ban_rem_a = rng.range_i64(0, ban_mod - 1);
        let ban_rem_b = (ban_rem_a + rng.range_i64(1, ban_mod - 1)) % ban_mod;
        Self {
            mod_m,
            target,
            min_len,
            max_len,
            elem_bias,
            req_odd_par,
            req_pos_par,
            req_m3_par,
            len_w,
            even_len_bonus,
            w0,
            w1,
            w2,
            w3,
            ban_mod,
            ban_rem_a,
            ban_rem_b,
        }
    }

    fn spec_text(&self) -> String {
        let Self {
            mod_m,
            target,
            min_len,
            max_len,
            elem_bias,
            req_odd_par,
            req_pos_par,
            req_m3_par,
            len_w,
            even_len_bonus,
            w0,
            w1,
            w2,
            w3,
            ban_mod,
            ban_rem_a,
            ban_rem_b,
        } = *self;
        let mod_hi = mod_m - 1;
        format!(
            "Given an integer array `nums` (up to length `{SLIDING_STRESS_LEN}` with window up to `{max_len}`, so an `O(n)` solution is strictly required), \
consider all contiguous subarrays `S = nums[l:r]` satisfying ALL SIX conditions:\n\
1. `{min_len} <= len(S) <= {max_len}`.\n\
2. `S` contains NO forbidden barrier element `x` with `x % {ban_mod} in {{{ban_rem_a}, {ban_rem_b}}}` (Python modulo).\n\
3. `sum(x + {elem_bias} for x in S) % {mod_m} == {target}` (Python modulo in `0..{mod_hi}`).\n\
4. The count of odd integers (`x & 1 == 1`) in `S` has parity `odd_count % 2 == {req_odd_par}`.\n\
5. The count of strictly positive integers (`x > 0`) in `S` has parity `pos_count % 2 == {req_pos_par}`.\n\
6. The count of multiples of 3 (`x % 3 == 0`) in `S` has parity `m3_count % 2 == {req_m3_par}`.\n\
Score each valid subarray `S` using 4-phase cyclic weights `W = ({w0}, {w1}, {w2}, {w3})` by \
`len(S) * {len_w} + sum(S[j] * W[j % 4] for j in range(len(S))) + ({even_len_bonus} if len(S) % 2 == 0 else 0)`. \
Return the MAXIMUM score over all valid subarrays `S`, or `-1` if no valid subarray exists."
        )
    }
}

pub fn ref_sliding_quadphase_budget(nums: &[i64], p: &SlidingQuadphaseBudgetParams) -> i64 {
    let n = nums.len();
    if n < p.min_len {
        return -1;
    }
    let weights = [p.w0, p.w1, p.w2, p.w3];
    let mut pref_m = vec![0i64; n + 1];
    let mut pref_o = vec![0u8; n + 1];
    let mut pref_pos = vec![0u8; n + 1];
    let mut pref_m3 = vec![0u8; n + 1];
    let mut pref_w = [
        vec![0i64; n + 1],
        vec![0i64; n + 1],
        vec![0i64; n + 1],
        vec![0i64; n + 1],
    ];

    for (i, &x) in nums.iter().enumerate() {
        pref_m[i + 1] = (pref_m[i] + x + p.elem_bias).rem_euclid(p.mod_m);
        pref_o[i + 1] = pref_o[i] ^ ((x & 1) as u8);
        pref_pos[i + 1] = pref_pos[i] ^ u8::from(x > 0);
        pref_m3[i + 1] = pref_m3[i] ^ u8::from(x.rem_euclid(3) == 0);
        for (phase, pref_phase) in pref_w.iter_mut().enumerate() {
            let w_idx = (i as isize - phase as isize).rem_euclid(4) as usize;
            pref_phase[i + 1] = pref_phase[i] + x * weights[w_idx];
        }
    }

    type Key = (i64, u8, u8, u8, usize);
    let mut buckets: BTreeMap<Key, VecDeque<(usize, i64)>> = BTreeMap::new();
    let mut best: Option<i64> = None;
    let mut seg_start = 0usize;

    for r in 1..=n {
        let rm = nums[r - 1].rem_euclid(p.ban_mod);
        if rm == p.ban_rem_a || rm == p.ban_rem_b {
            buckets.clear();
            seg_start = r;
            continue;
        }
        if r - seg_start < p.min_len {
            continue;
        }
        let l_add = r - p.min_len;
        let p_l = l_add & 3;
        let k_add = (
            pref_m[l_add],
            pref_o[l_add],
            pref_pos[l_add],
            pref_m3[l_add],
            p_l,
        );
        let val_l = -(l_add as i64) * p.len_w - pref_w[p_l][l_add];
        let dq_add = buckets.entry(k_add).or_default();
        while dq_add
            .back()
            .is_some_and(|&(_, back_val)| back_val <= val_l)
        {
            dq_add.pop_back();
        }
        dq_add.push_back((l_add, val_l));

        let need_m = (pref_m[r] - p.target).rem_euclid(p.mod_m);
        let need_o = pref_o[r] ^ p.req_odd_par;
        let need_pos = pref_pos[r] ^ p.req_pos_par;
        let need_m3 = pref_m3[r] ^ p.req_m3_par;
        let min_l = seg_start.max(r.saturating_sub(p.max_len));
        let r_par = r & 1;

        for (p_need, pref_phase) in pref_w.iter().enumerate() {
            if let Some(dq) = buckets.get_mut(&(need_m, need_o, need_pos, need_m3, p_need)) {
                while dq.front().is_some_and(|&(front_l, _)| front_l < min_l) {
                    dq.pop_front();
                }
                if let Some(&(_, front_val)) = dq.front() {
                    let bonus = if (r_par ^ (p_need & 1)) == 0 {
                        p.even_len_bonus
                    } else {
                        0
                    };
                    let cand = (r as i64) * p.len_w + pref_phase[r] + front_val + bonus;
                    best = Some(best.map_or(cand, |b| b.max(cand)));
                }
            }
        }
    }
    best.unwrap_or(-1)
}

fn gen_sliding_quadphase_budget_cases(
    p: &SlidingQuadphaseBudgetParams,
    rng: &mut Rng64,
) -> CasePair {
    let make_tc = |nums: Vec<i64>| -> PyAlgoTestCase {
        let ans = ref_sliding_quadphase_budget(&nums, p);
        PyAlgoTestCase {
            args: vec![JsonValue::Array(
                nums.into_iter().map(JsonValue::Int).collect(),
            )],
            expected: ans.to_string(),
        }
    };
    let min_small_n = 24usize.max(p.min_len + 14) as u64;
    let rand_nums = |rng: &mut Rng64, n: usize| -> Vec<i64> {
        (0..n).map(|_| rng.range_i64(-20, 30)).collect()
    };

    let mut public_checks = Vec::with_capacity(PUBLIC_CHECKS_PER_TASK);
    for _ in 0..PUBLIC_CHECKS_PER_TASK {
        let n = rng.range_u64(min_small_n, 56) as usize;
        public_checks.push(make_tc(rand_nums(rng, n)));
    }

    let mut hidden_tests = Vec::with_capacity(HIDDEN_TESTS_PER_TASK);
    // Edge case 0: too short (len < min_len) -> -1.
    let short_n = p.min_len.saturating_sub(1);
    hidden_tests.push(make_tc(rand_nums(rng, short_n)));
    // Edge case 1: all barriers (alternating ban_rem_a and ban_rem_b) -> -1.
    let barrier_nums: Vec<i64> = (0..12)
        .map(|k| {
            let rem = if k % 2 == 0 { p.ban_rem_a } else { p.ban_rem_b };
            rem + (k as i64 - 6) * p.ban_mod
        })
        .collect();
    hidden_tests.push(make_tc(barrier_nums));
    // Standard small hidden cases.
    while hidden_tests.len() < HIDDEN_TESTS_PER_TASK - SLIDING_STRESS_TESTS {
        let n = rng.range_u64(min_small_n, 64) as usize;
        hidden_tests.push(make_tc(rand_nums(rng, n)));
    }
    // Final hidden cases: `n = 5000` stress tests (defeat `O(n * max_len)` brute force).
    while hidden_tests.len() < HIDDEN_TESTS_PER_TASK {
        hidden_tests.push(make_tc(rand_nums(rng, SLIDING_STRESS_LEN)));
    }
    (public_checks, hidden_tests)
}

// ---------------------------------------------------------------------------
// Family 3: `envlab_t4_dp_mod_skip_quad`
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DpModSkipQuadParams {
    pub max_run: usize,
    pub mod_p: usize,
    pub req_m: usize,
    pub skip_pen: i64,
    pub consec_skip_extra: i64,
    pub pick_bias: i64,
    pub run_bonus: i64,
    pub quad_b: i64,
    pub b0: i64,
    pub b1: i64,
    pub b2: i64,
    pub b3: i64,
    pub mod_hit_bonus: i64,
    pub end_b: i64,
}

impl DpModSkipQuadParams {
    fn sample(rng: &mut Rng64) -> Self {
        const MOD_P_CHOICES: [usize; 2] = [3, 4];
        let mod_p = MOD_P_CHOICES[(rng.next_u64() as usize) % MOD_P_CHOICES.len()];
        let req_m = rng.range_u64(0, (mod_p - 1) as u64) as usize;
        Self {
            max_run: rng.range_u64(2, 4) as usize,
            mod_p,
            req_m,
            skip_pen: rng.range_i64(3, 18),
            consec_skip_extra: rng.range_i64(4, 16),
            pick_bias: rng.range_i64(-8, 16),
            run_bonus: rng.range_i64(2, 10),
            quad_b: rng.range_i64(1, 5),
            b0: rng.range_i64(-8, 12),
            b1: rng.range_i64(-8, 12),
            b2: rng.range_i64(-8, 12),
            b3: rng.range_i64(-8, 12),
            mod_hit_bonus: rng.range_i64(5, 19),
            end_b: rng.range_i64(2, 14),
        }
    }

    fn spec_text(&self) -> String {
        let Self {
            max_run,
            mod_p,
            req_m,
            skip_pen,
            consec_skip_extra,
            pick_bias,
            run_bonus,
            quad_b,
            b0,
            b1,
            b2,
            b3,
            mod_hit_bonus,
            end_b,
        } = *self;
        format!(
            "Given an integer array `nums` (0-indexed), decide for each element `nums[i]` whether to pick or skip it. \
You may never pick more than `{max_run}` consecutive elements. \
Picking `nums[i]` as the `r`-th consecutive picked element (`1 <= r <= {max_run}`) increments your total picked count `K` by 1 and adds \
`nums[i] + {pick_bias} + ({b0}, {b1}, {b2}, {b3})[i % 4] + (r - 1) * {run_bonus} + (r - 1) ** 2 * {quad_b} + ({mod_hit_bonus} if K % {mod_p} == 0 else 0)`. \
Skipping `nums[i]` resets your consecutive pick streak to `0` and incurs `-{skip_pen}`, PLUS an extra `-{consec_skip_extra}` if `nums[i-1]` was ALSO skipped (consecutive skip penalty; skipping `nums[0]` incurs only `-{skip_pen}`). \
At the end of the array, your total number of picked elements `K` MUST satisfy `K % {mod_p} == {req_m}`, and you add terminal bonus `r * {end_b}` where `r` is your final consecutive streak length. \
Return the maximum total score (`0` if `nums` is empty or no valid selection exists)."
        )
    }

    fn pick_gain(&self, i: usize, x: i64, nr: usize, nm: usize) -> i64 {
        let pos_b = [self.b0, self.b1, self.b2, self.b3][i & 3];
        let k = nr as i64 - 1;
        let mb = if nm == 0 { self.mod_hit_bonus } else { 0 };
        x + self.pick_bias + pos_b + k * self.run_bonus + k * k * self.quad_b + mb
    }
}

pub fn ref_dp_mod_skip_quad(nums: &[i64], p: &DpModSkipQuadParams) -> i64 {
    if nums.is_empty() || p.mod_p == 0 {
        return 0;
    }
    // State: dp[r][sk][m] where r in 0..=max_run, sk in 0..2 (prev skipped), m = K % mod_p.
    let mut dp: Vec<[Vec<Option<i64>>; 2]> = (0..=p.max_run)
        .map(|_| [vec![None; p.mod_p], vec![None; p.mod_p]])
        .collect();
    dp[0][0][0] = Some(0);

    for (i, &x) in nums.iter().enumerate() {
        let mut ndp: Vec<[Vec<Option<i64>>; 2]> = (0..=p.max_run)
            .map(|_| [vec![None; p.mod_p], vec![None; p.mod_p]])
            .collect();
        for (r, row) in dp.iter().enumerate() {
            for (sk, slot) in row.iter().enumerate() {
                for (m, &opt) in slot.iter().enumerate() {
                    let Some(cur) = opt else {
                        continue;
                    };
                    // Option 1: skip nums[i].
                    let sp = p.skip_pen + if sk == 1 { p.consec_skip_extra } else { 0 };
                    let v_skip = cur - sp;
                    ndp[0][1][m] = Some(ndp[0][1][m].map_or(v_skip, |prev| prev.max(v_skip)));

                    // Option 2: pick nums[i] as (r + 1)-th consecutive element.
                    if r < p.max_run {
                        let nr = r + 1;
                        let nm = (m + 1) % p.mod_p;
                        let v_pick = cur + p.pick_gain(i, x, nr, nm);
                        ndp[nr][0][nm] =
                            Some(ndp[nr][0][nm].map_or(v_pick, |prev| prev.max(v_pick)));
                    }
                }
            }
        }
        dp = ndp;
    }

    let mut best: Option<i64> = None;
    for (r, row) in dp.iter().enumerate() {
        for slot in row {
            if let Some(cur) = slot[p.req_m] {
                let cand = cur + r as i64 * p.end_b;
                best = Some(best.map_or(cand, |b| b.max(cand)));
            }
        }
    }
    best.unwrap_or(0)
}

fn gen_dp_mod_skip_quad_cases(p: &DpModSkipQuadParams, rng: &mut Rng64) -> CasePair {
    let make_tc = |nums: Vec<i64>| -> PyAlgoTestCase {
        let ans = ref_dp_mod_skip_quad(&nums, p);
        PyAlgoTestCase {
            args: vec![JsonValue::Array(
                nums.into_iter().map(JsonValue::Int).collect(),
            )],
            expected: ans.to_string(),
        }
    };
    let rand_nums = |rng: &mut Rng64, n: usize| -> Vec<i64> {
        (0..n).map(|_| rng.range_i64(-12, 20)).collect()
    };
    let mut public_checks = Vec::with_capacity(PUBLIC_CHECKS_PER_TASK);
    for _ in 0..PUBLIC_CHECKS_PER_TASK {
        let n = rng.range_u64(10, 24) as usize;
        public_checks.push(make_tc(rand_nums(rng, n)));
    }

    let mut hidden_tests = Vec::with_capacity(HIDDEN_TESTS_PER_TASK);
    // Edge case 0: empty input -> 0.
    hidden_tests.push(make_tc(Vec::new()));
    // Edge case 1: single element (tests unreachable K % mod_p == req_m when req_m >= 2).
    hidden_tests.push(make_tc(rand_nums(rng, 1)));
    // Edge case 2: all-negative array (catches bugs initializing best = 0 instead of -inf).
    let n_neg = rng.range_u64(8, 16) as usize;
    hidden_tests.push(make_tc(
        (0..n_neg).map(|_| rng.range_i64(-20, -5)).collect(),
    ));
    // Edge case 3: long all-positive run (forces max_run breaks + consec_skip_extra trade-off).
    let n_pos = rng.range_u64(14, 24) as usize;
    hidden_tests.push(make_tc((0..n_pos).map(|_| rng.range_i64(5, 20)).collect()));
    // Standard hidden cases 4..=14.
    for _ in 4..(HIDDEN_TESTS_PER_TASK - 1) {
        let n = rng.range_u64(10, 36) as usize;
        hidden_tests.push(make_tc(rand_nums(rng, n)));
    }
    // Larger hidden case 15: catches exponential backtracking.
    let big_n = rng.range_u64(80, 140) as usize;
    hidden_tests.push(make_tc(rand_nums(rng, big_n)));
    (public_checks, hidden_tests)
}

// ---------------------------------------------------------------------------
// Lockbox API (thin wrappers over the shared tiered core)
// ---------------------------------------------------------------------------

pub type PyAlgoT4Manifest = TieredPyAlgoManifest;
pub type GeneratedPyAlgoT4Lockbox = GeneratedTieredPyAlgoLockbox;

/// Default `8`-cohort (`32`-task, `512`-hidden-test) Tier-4 lockbox.
pub fn generate_python_algo_t4_lockbox(
    lockbox_id: &str,
) -> Result<GeneratedPyAlgoT4Lockbox, String> {
    generate_python_algo_t4_lockbox_with_cohorts(lockbox_id, CohortCount::DEFAULT)
}

/// Tier-4 lockbox with `cohorts x 4` tasks (`cohorts x 64` hidden tests/arm).
pub fn generate_python_algo_t4_lockbox_with_cohorts(
    lockbox_id: &str,
    cohorts: CohortCount,
) -> Result<GeneratedPyAlgoT4Lockbox, String> {
    generate_tiered_lockbox::<T4Family>(&PYTHON_ALGO_T4_SCHEMAS, lockbox_id, cohorts)
}

/// Parses and validates a Tier-4 manifest (shape read from the manifest, never hardcoded).
pub fn parse_python_algo_t4_manifest(
    bytes: &[u8],
    limits: ParseLimits,
) -> Result<PyAlgoT4Manifest, String> {
    TieredPyAlgoManifest::from_bytes(bytes, limits, &PYTHON_ALGO_T4_SCHEMAS)
}

pub fn verify_python_algo_t4_public_zero_leak(
    public_bytes: &[u8],
    manifest: Option<&PyAlgoT4Manifest>,
    limits: ParseLimits,
) -> Result<(), String> {
    verify_tiered_public_zero_leak(public_bytes, manifest, limits)
}

pub fn build_python_algo_t4_export_receipt(manifest: &PyAlgoT4Manifest) -> JsonValue {
    build_tiered_export_receipt(&PYTHON_ALGO_T4_SCHEMAS, manifest)
}

pub fn parse_t4_sealed_contracts_bytes(
    bytes: &[u8],
    limits: ParseLimits,
) -> Result<Vec<SealedPyAlgoContract>, String> {
    parse_tiered_sealed_contracts_bytes(bytes, limits, &PYTHON_ALGO_T4_SCHEMAS)
}

/// Pure single-use grading core: enforces single-use ledger consumption (`E_LOCKBOX_REPLAY_REFUSED`
/// on 2nd replay) and aggregates pre-executed outcomes into a zero-leak verdict bundle.
pub fn grade_python_algo_t4_outcomes(
    manifest: &PyAlgoT4Manifest,
    contracts: &[SealedPyAlgoContract],
    submission: &PyAlgoSubmission,
    outcomes_by_arm: &BTreeMap<String, Vec<SinglePyEvalOutcome>>,
    submission_sha256: &str,
    ledger: &LockboxLedger,
    consumed_at: &str,
) -> Result<GradedPyAlgoBundle, String> {
    grade_tiered_outcomes(
        &PYTHON_ALGO_T4_SCHEMAS,
        manifest,
        contracts,
        submission,
        outcomes_by_arm,
        ledger,
        GradeAttempt {
            submission_sha256,
            consumed_at,
        },
    )
}

#[cfg(test)]
mod tests;

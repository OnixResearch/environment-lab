#![forbid(unsafe_code)]

//! Independent single-use blind external lockbox (`envlab-python-algo-t2-lockbox-v1`)
//! for Path-A `K = 4` Tier-2 algorithmic synthesis evaluation (`Nemotron-RoutedSkill-RSI`).
//!
//! Pure Rust functional core, zero external dependencies, `#![forbid(unsafe_code)]`.
//! Subprocess Python 3 execution lives strictly in the imperative CLI shell (`src/main.rs`),
//! which passes pure per-task boolean/error outcomes into [`grade_python_algo_t2_outcomes`].
//!
//! Key invariants:
//! - **Independent Cryptographic Seed Domain (`seed_domain = "envlab_python_algo_t2_lockbox_v1"`):**
//!   4 Tier-2 algorithmic synthesis families x `N` cohorts (`--cohorts N`, `4..=32`, default `8`
//!   = 32 blind tasks / `512` hidden tests/arm; `16` = 64 tasks / `1,024` hidden tests/arm),
//!   generated from SplitMix64 seeded via SHA-256 of `(seed_domain, lockbox_id, ...)`, disjoint
//!   from `rsi-lab`'s Python RNG.
//! - **Zero-Label Router Alignment:**
//!   Each task uses the exact function name, signature, and self-contained specification phrasing
//!   for its Tier-2 family (`solve_bv64_bitpack_merge_lanes`, `solve_parity_shortest_path`,
//!   `solve_sliding_subarray_mod`, `solve_dp_forbid_run`).
//! - **Strictly Stripped Public Export (`expected == {}`, `hidden_tests == []`):**
//!   `public_tasks.json` exposes ONLY `task_id`, `cohort_index`, `episode_index`, `fn_name`,
//!   `signature`, self-contained `prompt`, 2 `public_checks`, `expected: {}`, and `hidden_tests: []`.
//! - **Multi-Arm Single-Use Grading (2..=16 arms in one pass):**
//!   Grades all submitted arms (`arms` + optional `extra_arms`) against the same sealed hidden
//!   tests in a single pass, emits strictly aggregate-only verdicts including complete ordered
//!   `all_paired_comparisons` covered by `verdict_digest_sha256`, and refuses any 2nd replay
//!   with `E_LOCKBOX_REPLAY_REFUSED`.

use crate::json::{JsonValue, ParseLimits};
use crate::python_algo_lockbox::{
    GradedPyAlgoBundle, PyAlgoSubmission, PyAlgoTestCase, SealedPyAlgoContract, SinglePyEvalOutcome,
};
use crate::python_algo_tiered::{
    build_tiered_export_receipt, generate_tiered_lockbox, grade_tiered_outcomes,
    parse_tiered_sealed_contracts_bytes, verify_tiered_public_zero_leak, CohortCount,
    GeneratedTieredPyAlgoLockbox, GradeAttempt, Rng64, TieredFamily, TieredPyAlgoManifest,
    TieredSchemas, TieredTaskInstance,
};
use crate::rsi::LockboxLedger;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, VecDeque};

pub const PYTHON_ALGO_T2_LOCKBOX_ID: &str = "envlab-python-algo-t2-lockbox-v1";
pub const PYTHON_ALGO_T2_SEED_DOMAIN: &str = "envlab_python_algo_t2_lockbox_v1";

pub const PYTHON_ALGO_T2_MANIFEST_SCHEMA: &str = "environment-lab.python-algo-t2-manifest.v1";
pub const PYTHON_ALGO_T2_PUBLIC_SCHEMA: &str = "environment-lab.python-algo-t2-public-tasks.v1";
pub const PYTHON_ALGO_T2_SEALED_SCHEMA: &str = "environment-lab.python-algo-t2-sealed-contracts.v1";
pub const PYTHON_ALGO_T2_EXPORT_RECEIPT_SCHEMA: &str =
    "environment-lab.python-algo-t2-export-receipt.v1";
pub const PYTHON_ALGO_T2_SUBMISSION_SCHEMA: &str = "environment-lab.python-algo-t2-submission.v1";
pub const PYTHON_ALGO_T2_VERDICT_SCHEMA: &str = "environment-lab.python-algo-t2-verdict.v1";
pub const PYTHON_ALGO_T2_RECEIPT_SCHEMA: &str = "environment-lab.python-algo-t2-receipt.v1";

pub use crate::python_algo_tiered::{
    DEFAULT_COHORTS, EPISODES_PER_COHORT, HIDDEN_TESTS_PER_TASK, MAX_COHORTS, MIN_COHORTS,
    PUBLIC_CHECKS_PER_TASK,
};
/// Default (backward-compatible) cohort count; use [`CohortCount`] for other sizes.
pub const COHORT_COUNT: usize = DEFAULT_COHORTS;
pub const TOTAL_EPISODES: usize = COHORT_COUNT * EPISODES_PER_COHORT; // 32
pub const TOTAL_HIDDEN_TESTS: usize = TOTAL_EPISODES * HIDDEN_TESTS_PER_TASK; // 512

pub const FAMILY_BITPACK_ACC_NIBBLE: &str = "envlab_t2_bitpack_acc_nibble";
pub const FAMILY_PARITY_HARD_COST: &str = "envlab_t2_parity_hard_cost";
pub const FAMILY_SLIDING_TRIPHASE: &str = "envlab_t2_sliding_triphase";
pub const FAMILY_DP_DECAY: &str = "envlab_t2_dp_decay";

pub const ALL_T2_LOCKBOX_FAMILIES: [&str; 4] = [
    FAMILY_BITPACK_ACC_NIBBLE,
    FAMILY_PARITY_HARD_COST,
    FAMILY_SLIDING_TRIPHASE,
    FAMILY_DP_DECAY,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum T2Family {
    BitpackAccNibble,
    ParityHardCost,
    SlidingTriphase,
    DpDecay,
}

impl T2Family {
    pub const ALL: [Self; 4] = [
        Self::BitpackAccNibble,
        Self::ParityHardCost,
        Self::SlidingTriphase,
        Self::DpDecay,
    ];

    pub const fn family_id(self) -> &'static str {
        match self {
            Self::BitpackAccNibble => FAMILY_BITPACK_ACC_NIBBLE,
            Self::ParityHardCost => FAMILY_PARITY_HARD_COST,
            Self::SlidingTriphase => FAMILY_SLIDING_TRIPHASE,
            Self::DpDecay => FAMILY_DP_DECAY,
        }
    }

    pub const fn fn_name(self) -> &'static str {
        match self {
            Self::BitpackAccNibble => "solve_bv64_bitpack_merge_lanes",
            Self::ParityHardCost => "solve_parity_shortest_path",
            Self::SlidingTriphase => "solve_sliding_subarray_mod",
            Self::DpDecay => "solve_dp_forbid_run",
        }
    }

    pub const fn signature(self) -> &'static str {
        match self {
            Self::BitpackAccNibble => "def solve_bv64_bitpack_merge_lanes(a: int, b: int) -> int:",
            Self::ParityHardCost => {
                "def solve_parity_shortest_path(n: int, edges: list[tuple[int, int, int]]) -> int:"
            }
            Self::SlidingTriphase => "def solve_sliding_subarray_mod(nums: list[int]) -> int:",
            Self::DpDecay => "def solve_dp_forbid_run(nums: list[int]) -> int:",
        }
    }
}

// ---------------------------------------------------------------------------
// Family 1: `envlab_t2_bitpack_acc_nibble`
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BitpackAccNibbleParams {
    pub rounds: usize,
    pub poly: u16,
    pub mul_c: u8,
    pub xor_salt: u8,
    pub lane_step: u8,
    pub shift_d: usize,
    pub rot_r: u32,
    pub bias: u8,
    pub acc_rot: u32,
}

impl BitpackAccNibbleParams {
    fn sample(rng: &mut Rng64) -> Self {
        const POLYS: [u16; 3] = [0x11B, 0x11D, 0x12B];
        let rounds = rng.range_u64(4, 6) as usize;
        let poly = POLYS[(rng.next_u64() as usize) % POLYS.len()];
        let mul_c = ((rng.range_u64(3, 19) | 1) & 0xFF) as u8;
        let xor_salt = rng.range_u64(1, 255) as u8;
        let lane_step = rng.range_u64(3, 29) as u8;
        let shift_d = rng.range_u64(1, 7) as usize;
        let rot_r = rng.range_u64(5, 59) as u32;
        let bias = rng.range_u64(1, 63) as u8;
        let acc_rot = rng.range_u64(7, 55) as u32;
        Self {
            rounds,
            poly,
            mul_c,
            xor_salt,
            lane_step,
            shift_d,
            rot_r,
            bias,
            acc_rot,
        }
    }

    fn spec_text(&self) -> String {
        format!(
            "Given 64-bit unsigned integers `a` and `b`, initialize `state = (a ^ b) & 0xFFFFFFFFFFFFFFFF`, `acc = 0`, \
and run `{}` rounds (`r = 0 .. {}`) of the following 8-lane (byte `i` at bits `8*i .. 8*i+7`) transform:\n\
1. Extract 8 bytes `L[i] = (state >> (8*i)) & 0xFF`.\n\
2. Compute `S[i] = gf256_mul(L[i], {}, poly=0x{:x}) ^ (({} + i * {} + r * 17) & 0xFF)` \
(standard GF(2^8) polynomial multiplication reduced modulo `0x{:x}`).\n\
3. Let `carry = (state.bit_count() + r) & 1` (computed on `state` at the start of round `r`), and simultaneously set \
`M[i] = (S[i] + S[(i + {}) % 8] + carry * {}) & 0xFF` for all `i in 0..7`. \
If `r` is odd (`r % 2 == 1`), reverse `M` and swap the upper and lower 4-bit nibbles of each byte (`((m >> 4) | ((m & 0xF) << 4))`).\n\
4. Pack `M[0..7]` into 64-bit unsigned `packed`, update `state = rotl64(packed, {}) ^ rotl64(b & 0xFFFFFFFFFFFFFFFF, (r * 7) % 64)`, \
and accumulate `acc = (acc ^ rotl64(state, (r * 11 + {}) % 64)) & 0xFFFFFFFFFFFFFFFF`.\n\
Return the final 64-bit unsigned `(state ^ acc) & 0xFFFFFFFFFFFFFFFF`.",
            self.rounds,
            self.rounds - 1,
            self.mul_c,
            self.poly,
            self.xor_salt,
            self.lane_step,
            self.poly,
            self.shift_d,
            self.bias,
            self.rot_r,
            self.acc_rot,
        )
    }
}

pub fn gf256_mul(mut x: u8, mut y: u8, poly: u16) -> u8 {
    let mut res: u8 = 0;
    let poly_low = (poly & 0xFF) as u8;
    for _ in 0..8 {
        if (y & 1) != 0 {
            res ^= x;
        }
        let hi = (x & 0x80) != 0;
        x = x.wrapping_shl(1);
        if hi {
            x ^= poly_low;
        }
        y >>= 1;
    }
    res
}

pub fn ref_bitpack_acc_nibble(a: u64, b: u64, p: &BitpackAccNibbleParams) -> u64 {
    let mut state = a ^ b;
    let b_mask = b;
    let mut acc: u64 = 0;
    for r in 0..p.rounds {
        let mut lanes = [0u8; 8];
        for (i, lane) in lanes.iter_mut().enumerate() {
            *lane = ((state >> (8 * i)) & 0xFF) as u8;
        }
        let mut sub = [0u8; 8];
        for i in 0..8usize {
            let salt = ((p.xor_salt as usize)
                .wrapping_add(i.wrapping_mul(p.lane_step as usize))
                .wrapping_add(r.wrapping_mul(17))
                & 0xFF) as u8;
            sub[i] = gf256_mul(lanes[i], p.mul_c, p.poly) ^ salt;
        }
        let carry = ((state.count_ones() as usize + r) & 1) as u16;
        let mut mixed = [0u8; 8];
        for i in 0..8 {
            let s_cur = sub[i] as u16;
            let s_nxt = sub[(i + p.shift_d) % 8] as u16;
            mixed[i] = ((s_cur + s_nxt + carry * (p.bias as u16)) & 0xFF) as u8;
        }
        if (r & 1) == 1 {
            mixed.reverse();
            for m in &mut mixed {
                *m = (*m >> 4) | ((*m & 0x0F) << 4);
            }
        }
        let mut packed: u64 = 0;
        for (i, &m) in mixed.iter().enumerate() {
            packed |= (m as u64) << (8 * i);
        }
        let b_rot = ((r * 7) % 64) as u32;
        state = packed.rotate_left(p.rot_r & 63) ^ b_mask.rotate_left(b_rot);
        let a_rot = ((r * 11 + p.acc_rot as usize) % 64) as u32;
        acc ^= state.rotate_left(a_rot);
    }
    state ^ acc
}

fn gen_bitpack_cases(
    p: &BitpackAccNibbleParams,
    rng: &mut Rng64,
) -> (Vec<PyAlgoTestCase>, Vec<PyAlgoTestCase>) {
    let make_tc = |a: u64, b: u64| -> PyAlgoTestCase {
        let ans = ref_bitpack_acc_nibble(a, b, p);
        PyAlgoTestCase {
            args: vec![JsonValue::Uint(a), JsonValue::Uint(b)],
            expected: ans.to_string(),
        }
    };
    let mut public_checks = Vec::with_capacity(PUBLIC_CHECKS_PER_TASK);
    for _ in 0..PUBLIC_CHECKS_PER_TASK {
        let a = rng.next_u64();
        let b = rng.next_u64();
        public_checks.push(make_tc(a, b));
    }
    let mut hidden_tests = Vec::with_capacity(HIDDEN_TESTS_PER_TASK);
    let edge_pairs: [(u64, u64); 3] = [
        (0, 0),
        (u64::MAX, 0),
        (0xFEDC_BA98_7654_3210, 0x0123_4567_89AB_CDEF),
    ];
    for &(a, b) in &edge_pairs {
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
// Family 2: `envlab_t2_parity_hard_cost`
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParityHardCostParams {
    pub mod_k: usize,
    pub rem_a: usize,
    pub rem_b: usize,
    pub edge_bias: i64,
    pub w_mult: i64,
    pub rem_pen: i64,
    pub start_fee: i64,
}

impl ParityHardCostParams {
    fn sample(rng: &mut Rng64) -> Self {
        let mod_k = rng.range_u64(3, 6) as usize;
        let rem_a = rng.range_u64(0, (mod_k - 1) as u64) as usize;
        let rem_b = (rem_a + rng.range_u64(1, (mod_k - 1) as u64) as usize) % mod_k;
        let edge_bias = rng.range_i64(1, 35);
        let w_mult = rng.range_i64(1, 8);
        let rem_pen = rng.range_i64(2, 15);
        let start_fee = rng.range_i64(0, 45);
        Self {
            mod_k,
            rem_a,
            rem_b,
            edge_bias,
            w_mult,
            rem_pen,
            start_fee,
        }
    }

    fn spec_text(&self) -> String {
        format!(
            "Given a directed graph on `n` vertices `0..n-1` with weighted edges `(u, v, w)`, \
starting at node `0` incurs an entry fee of `{}`. When departing a vertex after `t` prior edges (`r = t % {}`), \
each edge traversal costs `w * {} + {} + r * {}`. \
Find the minimum total cost of a walk from `0` to `n-1` whose total number of traversed edges is congruent to either `{}` OR `{} (mod {})`. Return `-1` if unreachable.",
            self.start_fee,
            self.mod_k,
            self.w_mult,
            self.edge_bias,
            self.rem_pen,
            self.rem_a,
            self.rem_b,
            self.mod_k,
        )
    }
}

pub fn ref_parity_hard_cost(
    n: usize,
    edges: &[(usize, usize, i64)],
    p: &ParityHardCostParams,
) -> i64 {
    if n == 0 || p.mod_k == 0 {
        return -1;
    }
    let mut adj: Vec<Vec<(usize, i64)>> = vec![Vec::new(); n];
    for &(u, v, w) in edges {
        if u < n && v < n {
            adj[u].push((v, w * p.w_mult + p.edge_bias));
        }
    }
    const INF: i64 = 1_000_000_000_000_000_000;
    let mut dist = vec![vec![INF; p.mod_k]; n];
    dist[0][0] = p.start_fee;
    let mut pq: BinaryHeap<Reverse<(i64, usize, usize)>> = BinaryHeap::new();
    pq.push(Reverse((p.start_fee, 0, 0)));
    while let Some(Reverse((d, u, r))) = pq.pop() {
        if d > dist[u][r] {
            continue;
        }
        let nr = (r + 1) % p.mod_k;
        let step_pen = (r as i64) * p.rem_pen;
        for &(v, w) in &adj[u] {
            let nd = d.saturating_add(w).saturating_add(step_pen);
            if nd < dist[v][nr] {
                dist[v][nr] = nd;
                pq.push(Reverse((nd, v, nr)));
            }
        }
    }
    let ans = dist[n - 1][p.rem_a].min(dist[n - 1][p.rem_b]);
    if ans >= INF {
        -1
    } else {
        ans
    }
}

fn gen_parity_cases(
    p: &ParityHardCostParams,
    rng: &mut Rng64,
) -> (Vec<PyAlgoTestCase>, Vec<PyAlgoTestCase>) {
    let make_tc = |n: usize, edges: Vec<(usize, usize, i64)>| -> PyAlgoTestCase {
        let ans = ref_parity_hard_cost(n, &edges, p);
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
    let sample_graph =
        |rng: &mut Rng64, min_n: u64, max_n: u64| -> (usize, Vec<(usize, usize, i64)>) {
            let n = rng.range_u64(min_n, max_n) as usize;
            let mut edges = Vec::new();
            for u in 0..n {
                let deg = rng.range_u64(1, 3) as usize;
                for _ in 0..deg {
                    let v = rng.range_u64(0, (n - 1) as u64) as usize;
                    if v != u {
                        edges.push((u, v, rng.range_i64(1, 15)));
                    }
                }
            }
            (n, edges)
        };

    let mut public_checks = Vec::with_capacity(PUBLIC_CHECKS_PER_TASK);
    for _ in 0..PUBLIC_CHECKS_PER_TASK {
        let (n, edges) = sample_graph(rng, 5, 11);
        public_checks.push(make_tc(n, edges));
    }
    let mut hidden_tests = Vec::with_capacity(HIDDEN_TESTS_PER_TASK);
    // Disconnected target (unreachable -> -1)
    hidden_tests.push(make_tc(5, vec![(0, 1, 3), (1, 2, 4), (2, 0, 5)]));
    // Single-node graph (tests 0-edge start_fee vs unreachable)
    hidden_tests.push(make_tc(1, Vec::new()));
    // Random graphs including larger ones up to n = 24
    for idx in 2..HIDDEN_TESTS_PER_TASK {
        let (n, edges) = if idx >= 12 {
            sample_graph(rng, 14, 24)
        } else {
            sample_graph(rng, 5, 13)
        };
        hidden_tests.push(make_tc(n, edges));
    }
    (public_checks, hidden_tests)
}

// ---------------------------------------------------------------------------
// Family 3: `envlab_t2_sliding_triphase`
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlidingTriphaseParams {
    pub mod_m: i64,
    pub target: i64,
    pub min_len: usize,
    pub max_len: usize,
    pub elem_bias: i64,
    pub req_odd_par: u8,
    pub len_w: i64,
    pub w0: i64,
    pub w1: i64,
    pub w2: i64,
    pub ban_mod: i64,
    pub ban_rem: i64,
}

impl SlidingTriphaseParams {
    fn sample(rng: &mut Rng64) -> Self {
        let mod_m = rng.range_i64(5, 37);
        let target = rng.range_i64(0, mod_m - 1);
        let min_len = rng.range_u64(3, 5) as usize;
        let max_len = min_len + rng.range_u64(5, 14) as usize;
        let elem_bias = rng.range_i64(-12, 20);
        let req_odd_par = rng.range_u64(0, 1) as u8;
        let len_w = rng.range_i64(3, 15);
        let w0 = rng.range_i64(1, 5);
        let w1 = rng.range_i64(-5, -1);
        let w2 = rng.range_i64(2, 6);
        let ban_mod = rng.range_i64(7, 13);
        let ban_rem = rng.range_i64(0, ban_mod - 1);
        Self {
            mod_m,
            target,
            min_len,
            max_len,
            elem_bias,
            req_odd_par,
            len_w,
            w0,
            w1,
            w2,
            ban_mod,
            ban_rem,
        }
    }

    fn spec_text(&self) -> String {
        format!(
            "Given an integer array `nums` (up to length `5000`, so an `O(n)` solution is required), \
consider all contiguous subarrays `S = nums[l:r]` satisfying ALL FOUR conditions:\n\
1. `{} <= len(S) <= {}`.\n\
2. `S` contains NO forbidden barrier element `x` with `x % {} == {}` (Python modulo in `0..{}`).\n\
3. `sum(x + {} for x in S) % {} == {}` (Python modulo in `0..{}`).\n\
4. The count of odd integers (`x & 1 == 1`) in `S` has parity `count % 2 == {}`.\n\
Define the 3-phase cyclic weighted sum of `S` using 0-based index `j` INSIDE `S` and weights `W = ({}, {}, {})`: \
`cyc_sum(S) = sum(S[j] * W[j % 3] for j in range(len(S)))`. \
Return the MAXIMUM value of `len(S) * {} + cyc_sum(S)` over all valid subarrays `S`, or `-1` if no valid subarray exists.",
            self.min_len,
            self.max_len,
            self.ban_mod,
            self.ban_rem,
            self.ban_mod - 1,
            self.elem_bias,
            self.mod_m,
            self.target,
            self.mod_m - 1,
            self.req_odd_par,
            self.w0,
            self.w1,
            self.w2,
            self.len_w,
        )
    }
}

pub fn ref_sliding_triphase(nums: &[i64], p: &SlidingTriphaseParams) -> i64 {
    let n = nums.len();
    if n < p.min_len {
        return -1;
    }
    let weights = [p.w0, p.w1, p.w2];
    let mut pref_m = vec![0i64; n + 1];
    let mut pref_o = vec![0u8; n + 1];
    let mut pref_w = [vec![0i64; n + 1], vec![0i64; n + 1], vec![0i64; n + 1]];

    for (i, &x) in nums.iter().enumerate() {
        pref_m[i + 1] = (pref_m[i] + x + p.elem_bias).rem_euclid(p.mod_m);
        pref_o[i + 1] = pref_o[i] ^ ((x & 1) as u8);
        for (phase, pref_phase) in pref_w.iter_mut().enumerate() {
            let w_idx = (i as isize - phase as isize).rem_euclid(3) as usize;
            pref_phase[i + 1] = pref_phase[i] + x * weights[w_idx];
        }
    }

    let mut buckets: BTreeMap<(i64, u8, usize), VecDeque<(usize, i64)>> = BTreeMap::new();
    const NEG: i64 = -1_000_000_000_000_000_000;
    let mut best = NEG;
    let mut seg_start = 0usize;

    for r in 1..=n {
        if nums[r - 1].rem_euclid(p.ban_mod) == p.ban_rem {
            buckets.clear();
            seg_start = r;
            continue;
        }
        if r - seg_start < p.min_len {
            continue;
        }
        let l_add = r - p.min_len;
        let p_l = l_add % 3;
        let k_add = (pref_m[l_add], pref_o[l_add], p_l);
        let val_l = -(l_add as i64) * p.len_w - pref_w[p_l][l_add];
        let dq_add = buckets.entry(k_add).or_default();
        while let Some(&(_, back_val)) = dq_add.back() {
            if back_val <= val_l {
                dq_add.pop_back();
            } else {
                break;
            }
        }
        dq_add.push_back((l_add, val_l));

        let need_m = (pref_m[r] - p.target).rem_euclid(p.mod_m);
        let need_o = pref_o[r] ^ p.req_odd_par;
        let min_l = seg_start.max(r.saturating_sub(p.max_len));

        for (p_need, pref_phase) in pref_w.iter().enumerate() {
            if let Some(dq) = buckets.get_mut(&(need_m, need_o, p_need)) {
                while let Some(&(front_l, _)) = dq.front() {
                    if front_l < min_l {
                        dq.pop_front();
                    } else {
                        break;
                    }
                }
                if let Some(&(_, front_val)) = dq.front() {
                    let cand = (r as i64) * p.len_w + pref_phase[r] + front_val;
                    if cand > best {
                        best = cand;
                    }
                }
            }
        }
    }

    if best <= NEG / 2 {
        -1
    } else {
        best
    }
}

fn gen_sliding_triphase_cases(
    p: &SlidingTriphaseParams,
    rng: &mut Rng64,
) -> (Vec<PyAlgoTestCase>, Vec<PyAlgoTestCase>) {
    let make_tc = |nums: Vec<i64>| -> PyAlgoTestCase {
        let ans = ref_sliding_triphase(&nums, p);
        PyAlgoTestCase {
            args: vec![JsonValue::Array(
                nums.into_iter().map(JsonValue::Int).collect(),
            )],
            expected: ans.to_string(),
        }
    };
    let min_pub_n = 9usize.max(p.min_len + 4) as u64;
    let mut public_checks = Vec::with_capacity(PUBLIC_CHECKS_PER_TASK);
    for _ in 0..PUBLIC_CHECKS_PER_TASK {
        let n = rng.range_u64(min_pub_n, 26) as usize;
        let nums: Vec<i64> = (0..n).map(|_| rng.range_i64(-20, 30)).collect();
        public_checks.push(make_tc(nums));
    }

    let mut hidden_tests = Vec::with_capacity(HIDDEN_TESTS_PER_TASK);
    // Edge case 0: too short (len < min_len) -> -1
    let short_nums: Vec<i64> = (0..p.min_len.saturating_sub(1))
        .map(|_| rng.range_i64(-20, 30))
        .collect();
    hidden_tests.push(make_tc(short_nums));
    // Edge case 1: all barriers -> -1
    let barrier_nums: Vec<i64> = (0..10)
        .map(|k| p.ban_rem + (k as i64 - 5) * p.ban_mod)
        .collect();
    hidden_tests.push(make_tc(barrier_nums));
    // Standard hidden cases 2..14
    for _ in 2..(HIDDEN_TESTS_PER_TASK - 1) {
        let n = rng.range_u64(min_pub_n, 48) as usize;
        let nums: Vec<i64> = (0..n).map(|_| rng.range_i64(-20, 30)).collect();
        hidden_tests.push(make_tc(nums));
    }
    // Final hidden case: large O(n) stress test (n in 2000..=4000) to catch O(n^2) timeouts
    let big_n = rng.range_u64(2000, 4000) as usize;
    let big_nums: Vec<i64> = (0..big_n).map(|_| rng.range_i64(-20, 30)).collect();
    hidden_tests.push(make_tc(big_nums));
    (public_checks, hidden_tests)
}

// ---------------------------------------------------------------------------
// Family 4: `envlab_t2_dp_decay`
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DpDecayParams {
    pub max_run: usize,
    pub skip_pen: i64,
    pub pick_bias: i64,
    pub run_bonus: i64,
    pub even_b: i64,
    pub odd_b: i64,
    pub end_b: i64,
}

impl DpDecayParams {
    fn sample(rng: &mut Rng64) -> Self {
        Self {
            max_run: rng.range_u64(2, 5) as usize,
            skip_pen: rng.range_i64(1, 30),
            pick_bias: rng.range_i64(-10, 20),
            run_bonus: rng.range_i64(1, 12),
            even_b: rng.range_i64(-8, 12),
            odd_b: rng.range_i64(-8, 12),
            end_b: rng.range_i64(2, 15),
        }
    }

    fn spec_text(&self) -> String {
        format!(
            "Given an integer array `nums` (0-indexed), decide for each element `nums[i]` whether to pick or skip it. \
You may never pick more than `{}` consecutive elements. Picking `nums[i]` as the `r`-th consecutive element (`1 <= r <= {}`) \
adds `nums[i] + {} + ({} if i % 2 == 0 else {}) + (r - 1) * {}`. \
Each skipped element incurs a penalty of `-{}`. At the end of the array, if your final streak length is `r`, add a terminal bonus `r * {}`. \
Return the maximum total score (`0` if `nums` is empty).",
            self.max_run,
            self.max_run,
            self.pick_bias,
            self.even_b,
            self.odd_b,
            self.run_bonus,
            self.skip_pen,
            self.end_b,
        )
    }
}

pub fn ref_dp_decay(nums: &[i64], p: &DpDecayParams) -> i64 {
    if nums.is_empty() {
        return 0;
    }
    const NEG: i64 = -1_000_000_000_000_000_000;
    let mut dp = vec![NEG; p.max_run + 1];
    dp[0] = 0;
    for (i, &x) in nums.iter().enumerate() {
        let mut ndp = vec![NEG; p.max_run + 1];
        let max_dp = dp.iter().copied().max().unwrap_or(NEG);
        ndp[0] = max_dp - p.skip_pen;
        let pos_b = if (i & 1) == 0 { p.even_b } else { p.odd_b };
        for r in 1..=p.max_run {
            if dp[r - 1] > NEG / 2 {
                ndp[r] = dp[r - 1] + x + p.pick_bias + pos_b + ((r - 1) as i64) * p.run_bonus;
            }
        }
        dp = ndp;
    }
    let mut best = NEG;
    for (r, &val) in dp.iter().enumerate() {
        if val > NEG / 2 {
            let cand = val + (r as i64) * p.end_b;
            if cand > best {
                best = cand;
            }
        }
    }
    best
}

fn gen_dp_decay_cases(
    p: &DpDecayParams,
    rng: &mut Rng64,
) -> (Vec<PyAlgoTestCase>, Vec<PyAlgoTestCase>) {
    let make_tc = |nums: Vec<i64>| -> PyAlgoTestCase {
        let ans = ref_dp_decay(&nums, p);
        PyAlgoTestCase {
            args: vec![JsonValue::Array(
                nums.into_iter().map(JsonValue::Int).collect(),
            )],
            expected: ans.to_string(),
        }
    };
    let mut public_checks = Vec::with_capacity(PUBLIC_CHECKS_PER_TASK);
    for _ in 0..PUBLIC_CHECKS_PER_TASK {
        let n = rng.range_u64(6, 18) as usize;
        let nums: Vec<i64> = (0..n).map(|_| rng.range_i64(-12, 20)).collect();
        public_checks.push(make_tc(nums));
    }

    let mut hidden_tests = Vec::with_capacity(HIDDEN_TESTS_PER_TASK);
    // Edge case 0: empty input -> 0
    hidden_tests.push(make_tc(Vec::new()));
    // Edge case 1: single element
    hidden_tests.push(make_tc(vec![rng.range_i64(-12, 20)]));
    // Standard hidden cases 2..14
    for _ in 2..(HIDDEN_TESTS_PER_TASK - 1) {
        let n = rng.range_u64(6, 36) as usize;
        let nums: Vec<i64> = (0..n).map(|_| rng.range_i64(-12, 20)).collect();
        hidden_tests.push(make_tc(nums));
    }
    // Larger hidden case 15: catches exponential backtracking
    let big_n = rng.range_u64(80, 140) as usize;
    let big_nums: Vec<i64> = (0..big_n).map(|_| rng.range_i64(-12, 20)).collect();
    hidden_tests.push(make_tc(big_nums));
    (public_checks, hidden_tests)
}

// ---------------------------------------------------------------------------
// Manifest & Lockbox Generation (shared tiered core)
// ---------------------------------------------------------------------------

/// Tier-2 schema/seed-domain identity consumed by the shared tiered core.
pub const PYTHON_ALGO_T2_SCHEMAS: TieredSchemas = TieredSchemas {
    tier_label: "python-algo-t2",
    title_label: "Python-Algo-T2",
    seed_domain: PYTHON_ALGO_T2_SEED_DOMAIN,
    task_id_prefix: "pyalgot2",
    manifest: PYTHON_ALGO_T2_MANIFEST_SCHEMA,
    public: PYTHON_ALGO_T2_PUBLIC_SCHEMA,
    sealed: PYTHON_ALGO_T2_SEALED_SCHEMA,
    export_receipt: PYTHON_ALGO_T2_EXPORT_RECEIPT_SCHEMA,
    verdict: PYTHON_ALGO_T2_VERDICT_SCHEMA,
    receipt: PYTHON_ALGO_T2_RECEIPT_SCHEMA,
};

pub type PyAlgoT2Manifest = TieredPyAlgoManifest;
pub type GeneratedPyAlgoT2Lockbox = GeneratedTieredPyAlgoLockbox;

impl TieredFamily for T2Family {
    const ALL: [Self; EPISODES_PER_COHORT] = T2Family::ALL;

    fn family_id(self) -> &'static str {
        T2Family::family_id(self)
    }

    fn fn_name(self) -> &'static str {
        T2Family::fn_name(self)
    }

    fn signature(self) -> &'static str {
        T2Family::signature(self)
    }

    fn generate(self, rng: &mut Rng64) -> TieredTaskInstance {
        let (prompt, public_checks, hidden_tests) = generate_task_instance(self, rng);
        TieredTaskInstance {
            prompt,
            public_checks,
            hidden_tests,
        }
    }
}

fn generate_task_instance(
    family: T2Family,
    rng: &mut Rng64,
) -> (String, Vec<PyAlgoTestCase>, Vec<PyAlgoTestCase>) {
    match family {
        T2Family::BitpackAccNibble => {
            let params = BitpackAccNibbleParams::sample(rng);
            let spec = params.spec_text();
            let (pub_c, hid_c) = gen_bitpack_cases(&params, rng);
            (spec, pub_c, hid_c)
        }
        T2Family::ParityHardCost => {
            let params = ParityHardCostParams::sample(rng);
            let spec = params.spec_text();
            let (pub_c, hid_c) = gen_parity_cases(&params, rng);
            (spec, pub_c, hid_c)
        }
        T2Family::SlidingTriphase => {
            let params = SlidingTriphaseParams::sample(rng);
            let spec = params.spec_text();
            let (pub_c, hid_c) = gen_sliding_triphase_cases(&params, rng);
            (spec, pub_c, hid_c)
        }
        T2Family::DpDecay => {
            let params = DpDecayParams::sample(rng);
            let spec = params.spec_text();
            let (pub_c, hid_c) = gen_dp_decay_cases(&params, rng);
            (spec, pub_c, hid_c)
        }
    }
}

/// Backward-compatible `8`-cohort (`32`-task, `512`-hidden-test) Tier-2 lockbox.
pub fn generate_python_algo_t2_lockbox(
    lockbox_id: &str,
) -> Result<GeneratedPyAlgoT2Lockbox, String> {
    generate_python_algo_t2_lockbox_with_cohorts(lockbox_id, CohortCount::DEFAULT)
}

/// Tier-2 lockbox with `cohorts x 4` tasks (`cohorts x 64` hidden tests/arm). For
/// [`CohortCount::DEFAULT`] the output is byte-identical to [`generate_python_algo_t2_lockbox`].
pub fn generate_python_algo_t2_lockbox_with_cohorts(
    lockbox_id: &str,
    cohorts: CohortCount,
) -> Result<GeneratedPyAlgoT2Lockbox, String> {
    generate_tiered_lockbox::<T2Family>(&PYTHON_ALGO_T2_SCHEMAS, lockbox_id, cohorts)
}

/// Parses and validates a Tier-2 manifest (shape read from the manifest, never hardcoded).
pub fn parse_python_algo_t2_manifest(
    bytes: &[u8],
    limits: ParseLimits,
) -> Result<PyAlgoT2Manifest, String> {
    TieredPyAlgoManifest::from_bytes(bytes, limits, &PYTHON_ALGO_T2_SCHEMAS)
}

pub fn verify_python_algo_t2_public_zero_leak(
    public_bytes: &[u8],
    manifest: Option<&PyAlgoT2Manifest>,
    limits: ParseLimits,
) -> Result<(), String> {
    verify_tiered_public_zero_leak(public_bytes, manifest, limits)
}

pub fn build_python_algo_t2_export_receipt(manifest: &PyAlgoT2Manifest) -> JsonValue {
    build_tiered_export_receipt(&PYTHON_ALGO_T2_SCHEMAS, manifest)
}

pub fn parse_t2_sealed_contracts_bytes(
    bytes: &[u8],
    limits: ParseLimits,
) -> Result<Vec<SealedPyAlgoContract>, String> {
    parse_tiered_sealed_contracts_bytes(bytes, limits, &PYTHON_ALGO_T2_SCHEMAS)
}

/// Pure single-use grading core: enforces single-use ledger consumption (`E_LOCKBOX_REPLAY_REFUSED`
/// on 2nd replay) and aggregates pre-executed outcomes into a zero-leak verdict bundle.
pub fn grade_python_algo_t2_outcomes(
    manifest: &PyAlgoT2Manifest,
    contracts: &[SealedPyAlgoContract],
    submission: &PyAlgoSubmission,
    outcomes_by_arm: &BTreeMap<String, Vec<SinglePyEvalOutcome>>,
    submission_sha256: &str,
    ledger: &LockboxLedger,
    consumed_at: &str,
) -> Result<GradedPyAlgoBundle, String> {
    grade_tiered_outcomes(
        &PYTHON_ALGO_T2_SCHEMAS,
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
mod tests {
    use super::*;
    use crate::json::to_pretty_string;
    use crate::python_algo_lockbox::{PyAlgoErrorCode, PyAlgoResponse, PyAlgoSubmissionArm};
    use crate::sha256::sha256_hex;

    // Independent brute-force GF(2^8) polynomial multiplication using carry-less multiply + mod.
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

    // Independent brute-force bitpack oracle using u128 masks and brute_gf256_mul.
    fn brute_bitpack_acc_nibble(a: u64, b: u64, p: &BitpackAccNibbleParams) -> u64 {
        let rotl = |x: u64, r: usize| -> u64 {
            let s = u32::try_from(r % 64).expect("r % 64 < 64");
            x.rotate_left(s)
        };
        let mut state = a ^ b;
        let mut acc = 0u64;
        for r in 0..p.rounds {
            let mut s_arr = [0u8; 8];
            for (i, slot) in s_arr.iter_mut().enumerate() {
                let byte = ((state >> (8 * i)) & 0xFF) as u8;
                let prod = brute_gf256_mul(byte, p.mul_c, p.poly);
                let salt =
                    ((p.xor_salt as usize + i * (p.lane_step as usize) + r * 17) & 0xFF) as u8;
                *slot = prod ^ salt;
            }
            let pop = (0..64).filter(|&bit| ((state >> bit) & 1) == 1).count();
            let carry = (pop + r) % 2;
            let mut m_arr = [0u8; 8];
            for i in 0..8 {
                let sum = s_arr[i] as usize
                    + s_arr[(i + p.shift_d) % 8] as usize
                    + carry * (p.bias as usize);
                m_arr[i] = (sum & 0xFF) as u8;
            }
            if r % 2 == 1 {
                let mut rev = [0u8; 8];
                for i in 0..8 {
                    let v = m_arr[7 - i];
                    rev[i] = ((v & 0x0F) << 4) | ((v & 0xF0) >> 4);
                }
                m_arr = rev;
            }
            let mut packed = 0u64;
            for (i, &byte) in m_arr.iter().enumerate() {
                packed |= (byte as u64) << (8 * i);
            }
            state = rotl(packed, p.rot_r as usize) ^ rotl(b, r * 7);
            acc ^= rotl(state, r * 11 + p.acc_rot as usize);
        }
        state ^ acc
    }

    // Independent Bellman-Ford / relaxation oracle for parity_hard_cost.
    fn brute_parity_hard_cost(
        n: usize,
        edges: &[(usize, usize, i64)],
        p: &ParityHardCostParams,
    ) -> i64 {
        if n == 0 {
            return -1;
        }
        const INF: i64 = 1_000_000_000_000_000_000;
        let states = n * p.mod_k;
        let mut dist = vec![vec![INF; p.mod_k]; n];
        dist[0][0] = p.start_fee;
        for _ in 0..states {
            let mut changed = false;
            for &(u, v, w) in edges {
                if u >= n || v >= n {
                    continue;
                }
                for r in 0..p.mod_k {
                    if dist[u][r] >= INF {
                        continue;
                    }
                    let nr = (r + 1) % p.mod_k;
                    let cost = w * p.w_mult + p.edge_bias + (r as i64) * p.rem_pen;
                    let cand = dist[u][r] + cost;
                    if cand < dist[v][nr] {
                        dist[v][nr] = cand;
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        let ans = dist[n - 1][p.rem_a].min(dist[n - 1][p.rem_b]);
        if ans >= INF {
            -1
        } else {
            ans
        }
    }

    // Independent O(n^3) brute-force subarray enumerator for sliding_triphase.
    fn brute_sliding_triphase(nums: &[i64], p: &SlidingTriphaseParams) -> i64 {
        let n = nums.len();
        let weights = [p.w0, p.w1, p.w2];
        let mut best: Option<i64> = None;
        for l in 0..n {
            for r in (l + p.min_len)..=(n.min(l + p.max_len)) {
                let slice = &nums[l..r];
                if slice.iter().any(|&x| x.rem_euclid(p.ban_mod) == p.ban_rem) {
                    continue;
                }
                let biased_sum: i64 = slice.iter().map(|&x| x + p.elem_bias).sum();
                if biased_sum.rem_euclid(p.mod_m) != p.target {
                    continue;
                }
                let odd_cnt = slice.iter().filter(|&&x| (x & 1) == 1).count();
                if (odd_cnt % 2) as u8 != p.req_odd_par {
                    continue;
                }
                let cyc_sum: i64 = slice
                    .iter()
                    .enumerate()
                    .map(|(j, &x)| x * weights[j % 3])
                    .sum();
                let score = (slice.len() as i64) * p.len_w + cyc_sum;
                best = Some(match best {
                    Some(cur) => cur.max(score),
                    None => score,
                });
            }
        }
        best.unwrap_or(-1)
    }

    // Independent O(2^n) exhaustive bitmask oracle for dp_decay.
    fn brute_dp_decay(nums: &[i64], p: &DpDecayParams) -> i64 {
        if nums.is_empty() {
            return 0;
        }
        let n = nums.len();
        let mut best = i64::MIN;
        for mask in 0u32..(1u32 << n) {
            let mut streak = 0usize;
            let mut valid = true;
            let mut score = 0i64;
            for (i, &x) in nums.iter().enumerate() {
                if ((mask >> i) & 1) == 1 {
                    streak += 1;
                    if streak > p.max_run {
                        valid = false;
                        break;
                    }
                    let pos_b = if i % 2 == 0 { p.even_b } else { p.odd_b };
                    score += x + p.pick_bias + pos_b + ((streak - 1) as i64) * p.run_bonus;
                } else {
                    streak = 0;
                    score -= p.skip_pen;
                }
            }
            if valid {
                score += (streak as i64) * p.end_b;
                best = best.max(score);
            }
        }
        best
    }

    #[test]
    fn cross_check_bitpack_acc_nibble_against_bruteforce() {
        let mut rng = Rng64::from_domain("test_bitpack_xcheck");
        for _ in 0..80 {
            let p = BitpackAccNibbleParams::sample(&mut rng);
            for _ in 0..4 {
                let a = rng.next_u64();
                let b = rng.next_u64();
                assert_eq!(
                    ref_bitpack_acc_nibble(a, b, &p),
                    brute_bitpack_acc_nibble(a, b, &p)
                );
            }
            assert_eq!(
                ref_bitpack_acc_nibble(0, 0, &p),
                brute_bitpack_acc_nibble(0, 0, &p)
            );
            assert_eq!(
                ref_bitpack_acc_nibble(u64::MAX, u64::MAX, &p),
                brute_bitpack_acc_nibble(u64::MAX, u64::MAX, &p)
            );
        }
    }

    #[test]
    fn cross_check_parity_hard_cost_against_bellman_ford() {
        let mut rng = Rng64::from_domain("test_parity_xcheck");
        for _ in 0..80 {
            let p = ParityHardCostParams::sample(&mut rng);
            let n = rng.range_u64(3, 10) as usize;
            let mut edges = Vec::new();
            for u in 0..n {
                for _ in 0..rng.range_u64(0, 3) {
                    let v = rng.range_u64(0, (n - 1) as u64) as usize;
                    if v != u {
                        edges.push((u, v, rng.range_i64(1, 15)));
                    }
                }
            }
            assert_eq!(
                ref_parity_hard_cost(n, &edges, &p),
                brute_parity_hard_cost(n, &edges, &p)
            );
        }
    }

    #[test]
    fn cross_check_sliding_triphase_against_bruteforce() {
        let mut rng = Rng64::from_domain("test_sliding_triphase_xcheck");
        for _ in 0..160 {
            let p = SlidingTriphaseParams::sample(&mut rng);
            let n = rng.range_u64(0, 35) as usize;
            let nums: Vec<i64> = (0..n).map(|_| rng.range_i64(-25, 35)).collect();
            assert_eq!(
                ref_sliding_triphase(&nums, &p),
                brute_sliding_triphase(&nums, &p),
                "mismatch for params={p:?}, nums={nums:?}"
            );
        }
    }

    #[test]
    fn cross_check_dp_decay_against_exhaustive_bitmask() {
        let mut rng = Rng64::from_domain("test_dp_decay_xcheck");
        for _ in 0..160 {
            let p = DpDecayParams::sample(&mut rng);
            let n = rng.range_u64(0, 12) as usize;
            let nums: Vec<i64> = (0..n).map(|_| rng.range_i64(-15, 25)).collect();
            assert_eq!(
                ref_dp_decay(&nums, &p),
                brute_dp_decay(&nums, &p),
                "mismatch for params={p:?}, nums={nums:?}"
            );
        }
    }

    #[test]
    fn lockbox_generation_determinism_balance_and_seed_isolation() {
        let g1 = generate_python_algo_t2_lockbox(PYTHON_ALGO_T2_LOCKBOX_ID).expect("gen 1");
        let g2 = generate_python_algo_t2_lockbox(PYTHON_ALGO_T2_LOCKBOX_ID).expect("gen 2");
        let g3 =
            generate_python_algo_t2_lockbox("envlab-python-algo-t2-lockbox-v2").expect("gen 3");

        assert_eq!(
            g1.manifest.public_tasks_sha256,
            g2.manifest.public_tasks_sha256
        );
        assert_eq!(
            g1.manifest.sealed_contracts_sha256,
            g2.manifest.sealed_contracts_sha256
        );
        assert_ne!(
            g1.manifest.public_tasks_sha256,
            g3.manifest.public_tasks_sha256
        );
        assert_ne!(
            g1.manifest.sealed_contracts_sha256,
            g3.manifest.sealed_contracts_sha256
        );

        assert_eq!(g1.manifest.cohort_count, COHORT_COUNT);
        assert_eq!(g1.manifest.episodes_per_cohort, EPISODES_PER_COHORT);
        assert_eq!(g1.manifest.total_episodes, TOTAL_EPISODES);
        assert_eq!(g1.manifest.hidden_tests_per_task, HIDDEN_TESTS_PER_TASK);
        assert_eq!(g1.manifest.total_hidden_tests, TOTAL_HIDDEN_TESTS);

        let pub_str = to_pretty_string(&g1.public_tasks_json);
        verify_python_algo_t2_public_zero_leak(
            pub_str.as_bytes(),
            Some(&g1.manifest),
            ParseLimits::default(),
        )
        .expect("public tasks pass zero-leak");

        let sealed_str = to_pretty_string(&g1.sealed_contracts_json);
        let contracts =
            parse_t2_sealed_contracts_bytes(sealed_str.as_bytes(), ParseLimits::default())
                .expect("parse sealed contracts");
        assert_eq!(contracts.len(), TOTAL_EPISODES);

        let mut family_counts: BTreeMap<&str, usize> = BTreeMap::new();
        for c in &contracts {
            assert_eq!(c.public_checks.len(), PUBLIC_CHECKS_PER_TASK);
            assert_eq!(c.hidden_tests.len(), HIDDEN_TESTS_PER_TASK);
            *family_counts.entry(c.family.as_str()).or_insert(0) += 1;
            if c.family == FAMILY_SLIDING_TRIPHASE {
                // Verify at least one large O(n) hidden test with n in 2000..=4000
                let has_large = c.hidden_tests.iter().any(|tc| {
                    tc.args
                        .first()
                        .and_then(JsonValue::as_array)
                        .is_some_and(|arr| (2000..=4000).contains(&arr.len()))
                });
                assert!(
                    has_large,
                    "sliding_triphase task {} missing large hidden test",
                    c.task_id
                );
            }
        }
        assert_eq!(family_counts.len(), 4);
        for fam in ALL_T2_LOCKBOX_FAMILIES {
            assert_eq!(
                family_counts.get(fam),
                Some(&8),
                "expected 8 tasks for {fam}"
            );
        }
    }

    /// Pinned pre-`--cohorts` (`d247900`) SHA-256s of the default Tier-2 lockbox: adding the
    /// optional cohort count must keep `--cohorts`-free seals byte-identical.
    const PINNED_T2_V1_PUBLIC_SHA256: &str =
        "cd5862a0fa79bd87c1d7124cdca564fd80b987bed8ab382a8c714a868abec85e";
    const PINNED_T2_V1_SEALED_SHA256: &str =
        "416b42bab2ab0d4d43758121935a87b461e06a853d76a2f73246de72b6670910";

    #[test]
    fn default_and_explicit_8_cohorts_are_byte_identical_to_pinned_v1() {
        let default = generate_python_algo_t2_lockbox(PYTHON_ALGO_T2_LOCKBOX_ID).expect("default");
        let explicit = generate_python_algo_t2_lockbox_with_cohorts(
            PYTHON_ALGO_T2_LOCKBOX_ID,
            CohortCount::new(8).expect("8"),
        )
        .expect("explicit 8");
        assert_eq!(default.manifest, explicit.manifest);
        assert_eq!(
            to_pretty_string(&default.manifest.to_json()),
            to_pretty_string(&explicit.manifest.to_json())
        );
        assert_eq!(
            default.manifest.public_tasks_sha256,
            PINNED_T2_V1_PUBLIC_SHA256
        );
        assert_eq!(
            default.manifest.sealed_contracts_sha256,
            PINNED_T2_V1_SEALED_SHA256
        );
    }

    #[test]
    fn sixteen_cohorts_yield_64_tasks_and_1024_hidden_tests_read_from_manifest() {
        let gen = generate_python_algo_t2_lockbox_with_cohorts(
            PYTHON_ALGO_T2_LOCKBOX_ID,
            CohortCount::new(16).expect("16"),
        )
        .expect("gen 16");
        assert_eq!(gen.manifest.cohort_count, 16);
        assert_eq!(gen.manifest.total_episodes, 64);
        assert_eq!(gen.manifest.total_hidden_tests, 1024);
        assert_eq!(gen.manifest.cohort_seeds.len(), 16);

        let manifest_str = to_pretty_string(&gen.manifest.to_json());
        let parsed = parse_python_algo_t2_manifest(manifest_str.as_bytes(), ParseLimits::default())
            .expect("parse manifest");
        assert_eq!(parsed, gen.manifest);

        let pub_str = to_pretty_string(&gen.public_tasks_json);
        verify_python_algo_t2_public_zero_leak(
            pub_str.as_bytes(),
            Some(&parsed),
            ParseLimits::default(),
        )
        .expect("zero-leak at 16 cohorts");
        // An 8-cohort manifest must refuse a 16-cohort public export (no hardcoded 32).
        let default = generate_python_algo_t2_lockbox(PYTHON_ALGO_T2_LOCKBOX_ID).expect("default");
        assert!(verify_python_algo_t2_public_zero_leak(
            pub_str.as_bytes(),
            Some(&default.manifest),
            ParseLimits::default()
        )
        .is_err());

        let sealed_str = to_pretty_string(&gen.sealed_contracts_json);
        let contracts =
            parse_t2_sealed_contracts_bytes(sealed_str.as_bytes(), ParseLimits::default())
                .expect("contracts");
        assert_eq!(contracts.len(), 64);
        let mut family_counts: BTreeMap<&str, usize> = BTreeMap::new();
        for c in &contracts {
            *family_counts.entry(c.family.as_str()).or_insert(0) += 1;
        }
        for fam in ALL_T2_LOCKBOX_FAMILIES {
            assert_eq!(
                family_counts.get(fam),
                Some(&16),
                "family balance for {fam}"
            );
        }
        // The first 32 tasks are exactly the default 8-cohort tasks (per-task seeding).
        let default_sealed = to_pretty_string(&default.sealed_contracts_json);
        let default_contracts =
            parse_t2_sealed_contracts_bytes(default_sealed.as_bytes(), ParseLimits::default())
                .expect("default contracts");
        assert_eq!(&contracts[..32], &default_contracts[..]);

        // Grading reads the 64-task shape from the manifest.
        let make_arm = |arm_id: &str| PyAlgoSubmissionArm {
            arm_id: arm_id.into(),
            model_sha256: format!("sha256:{arm_id}"),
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
            lockbox_id: PYTHON_ALGO_T2_LOCKBOX_ID.into(),
            arms: vec![make_arm("base"), make_arm("cand")],
        };
        let pass = SinglePyEvalOutcome {
            passed: true,
            public_passed: true,
            err_code: PyAlgoErrorCode::ENone,
            hidden_passed_count: HIDDEN_TESTS_PER_TASK,
        };
        let fail = SinglePyEvalOutcome {
            passed: false,
            public_passed: false,
            err_code: PyAlgoErrorCode::EPyEmpty,
            hidden_passed_count: 0,
        };
        let mut outcomes = BTreeMap::new();
        outcomes.insert("base".to_string(), vec![fail; 64]);
        outcomes.insert("cand".to_string(), vec![pass; 64]);
        let bundle = grade_python_algo_t2_outcomes(
            &parsed,
            &contracts,
            &sub,
            &outcomes,
            "sha256:t2-16",
            &gen.initial_ledger,
            "2026-12-10T00:00:00Z",
        )
        .expect("grade 16 cohorts");
        let v = bundle.aggregate_verdict_json.as_object().expect("verdict");
        assert_eq!(v.get("planned_episodes"), Some(&JsonValue::Uint(64)));
        assert_eq!(v.get("total_hidden_tests"), Some(&JsonValue::Uint(1024)));
        let arms = v.get("arms").and_then(JsonValue::as_array).expect("arms");
        let cand = arms[1].as_object().expect("cand");
        assert_eq!(
            cand.get("hidden_tests_passed_total"),
            Some(&JsonValue::Uint(1024))
        );
        assert_eq!(cand.get("hidden_tests_total"), Some(&JsonValue::Uint(1024)));
    }

    #[test]
    fn six_arm_all_paired_comparisons_digest_zero_leak_and_replay_refusal() {
        let gen = generate_python_algo_t2_lockbox(PYTHON_ALGO_T2_LOCKBOX_ID).expect("gen");
        let sealed_str = to_pretty_string(&gen.sealed_contracts_json);
        let contracts =
            parse_t2_sealed_contracts_bytes(sealed_str.as_bytes(), ParseLimits::default())
                .expect("parse sealed contracts");
        assert_eq!(contracts.len(), TOTAL_EPISODES);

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
                    claimed_pass: false,
                })
                .collect(),
        };
        let sub = PyAlgoSubmission {
            lockbox_id: PYTHON_ALGO_T2_LOCKBOX_ID.into(),
            arms: arm_names.iter().map(|&a| make_arm(a)).collect(),
        };

        let mk_outcomes = |pred: &dyn Fn(usize) -> bool| -> Vec<SinglePyEvalOutcome> {
            (0..TOTAL_EPISODES)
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
        outcomes.insert("G0_raw".into(), mk_outcomes(&|_| false));
        outcomes.insert("G1".into(), mk_outcomes(&|i| i < 16));
        outcomes.insert("G2".into(), mk_outcomes(&|_| true));
        outcomes.insert("frozen_G0".into(), mk_outcomes(&|i| i < 8));
        outcomes.insert("placebo_wrong_route".into(), mk_outcomes(&|i| i < 4));
        outcomes.insert("placebo_shuffled".into(), mk_outcomes(&|i| i < 6));

        let bundle = grade_python_algo_t2_outcomes(
            &gen.manifest,
            &contracts,
            &sub,
            &outcomes,
            "sha256:t2-sub-1",
            &gen.initial_ledger,
            "2026-12-08T23:55:00Z",
        )
        .expect("6-arm grading succeeds");

        let v_obj = bundle
            .aggregate_verdict_json
            .as_object()
            .expect("verdict object");
        let all_pairs = v_obj
            .get("all_paired_comparisons")
            .and_then(JsonValue::as_array)
            .expect("all_paired_comparisons");
        assert_eq!(all_pairs.len(), 30);

        let g2_vs_g0 = all_pairs
            .iter()
            .find_map(|p| {
                let o = p.as_object()?;
                if o.get("comparison").and_then(JsonValue::as_str) == Some("G2_vs_G0_raw") {
                    Some(o)
                } else {
                    None
                }
            })
            .expect("G2_vs_G0_raw contrast");
        assert_eq!(
            g2_vs_g0.get("candidate_only_win"),
            Some(&JsonValue::Uint(32))
        );
        assert_eq!(g2_vs_g0.get("baseline_only_win"), Some(&JsonValue::Uint(0)));
        let p_val = g2_vs_g0
            .get("p_one_sided")
            .and_then(JsonValue::as_f64)
            .expect("p_one_sided");
        assert!(p_val < 1e-9, "expected p < 1e-9, got {p_val}");

        // Verify digest matches pre-digest JSON
        let mut pre = v_obj.clone();
        pre.remove("verdict_digest_sha256");
        let recomputed = sha256_hex(to_pretty_string(&JsonValue::Object(pre)).as_bytes());
        assert_eq!(recomputed, bundle.verdict_digest_sha256);

        // Zero per-task or family leakage
        let serialized = to_pretty_string(&bundle.aggregate_verdict_json);
        for c in &contracts {
            assert!(!serialized.contains(&c.task_id));
        }
        assert!(!serialized.contains("envlab_t2_"));

        // 2nd replay MUST be refused with E_LOCKBOX_REPLAY_REFUSED
        let err = grade_python_algo_t2_outcomes(
            &gen.manifest,
            &contracts,
            &sub,
            &outcomes,
            "sha256:t2-sub-2",
            &bundle.updated_ledger,
            "2026-12-08T23:56:00Z",
        )
        .err()
        .expect("2nd replay refused");
        assert!(err.contains("E_LOCKBOX_REPLAY_REFUSED"), "got: {err}");
    }
}

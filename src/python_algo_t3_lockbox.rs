#![forbid(unsafe_code)]

//! Independent single-use blind external lockbox (`envlab-python-algo-t3-lockbox-v1`)
//! for Path-A `K = 4` Tier-3 algorithmic synthesis evaluation (`Nemotron-RoutedSkill-RSI-G3`).
//!
//! Pure Rust functional core, zero external dependencies, `#![forbid(unsafe_code)]`.
//! Subprocess Python 3 execution lives strictly in the imperative CLI shell (`src/main.rs`),
//! which passes pure per-task boolean/error outcomes into [`grade_python_algo_t3_outcomes`].
//! Manifest, generation, zero-leak export and multi-arm grading are shared with Tier-2 through
//! [`crate::python_algo_tiered`]; this module owns only the four Tier-3 families.
//!
//! Key invariants:
//! - **Independent Cryptographic Seed Domain (`seed_domain = "envlab_python_algo_t3_lockbox_v1"`):**
//!   4 Tier-3 families x `N` cohorts (`--cohorts N`, `4..=32`, default `8` = 32 blind tasks /
//!   `512` hidden tests/arm; `16` = 64 tasks / `1,024` hidden tests/arm), generated from
//!   SplitMix64 seeded via SHA-256 of `(seed_domain, lockbox_id, task_id, family_id)`, disjoint
//!   from both the Tier-2 lockbox and `rsi-lab`'s Python RNG.
//! - **Zero-Label Router Alignment:** each task keeps the exact function name, signature and
//!   self-contained specification phrasing of its `rsi-lab` Tier-3 family
//!   (`rs33_t3_bitpack_keysched`, `rs33_t3_parity_heat_dijkstra`, `rs33_t3_sliding_triphase_pos`,
//!   `rs33_t3_dp_quad_triphase`), so the `K = 4` TF-IDF router routes all four clusters cleanly.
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

pub const PYTHON_ALGO_T3_LOCKBOX_ID: &str = "envlab-python-algo-t3-lockbox-v1";
pub const PYTHON_ALGO_T3_SEED_DOMAIN: &str = "envlab_python_algo_t3_lockbox_v1";

pub const PYTHON_ALGO_T3_MANIFEST_SCHEMA: &str = "environment-lab.python-algo-t3-manifest.v1";
pub const PYTHON_ALGO_T3_PUBLIC_SCHEMA: &str = "environment-lab.python-algo-t3-public-tasks.v1";
pub const PYTHON_ALGO_T3_SEALED_SCHEMA: &str = "environment-lab.python-algo-t3-sealed-contracts.v1";
pub const PYTHON_ALGO_T3_EXPORT_RECEIPT_SCHEMA: &str =
    "environment-lab.python-algo-t3-export-receipt.v1";
pub const PYTHON_ALGO_T3_SUBMISSION_SCHEMA: &str = "environment-lab.python-algo-t3-submission.v1";
pub const PYTHON_ALGO_T3_VERDICT_SCHEMA: &str = "environment-lab.python-algo-t3-verdict.v1";
pub const PYTHON_ALGO_T3_RECEIPT_SCHEMA: &str = "environment-lab.python-algo-t3-receipt.v1";

/// Default (backward-compatible) cohort count; use [`CohortCount`] for other sizes.
pub const COHORT_COUNT: usize = DEFAULT_COHORTS;
pub const TOTAL_EPISODES: usize = COHORT_COUNT * EPISODES_PER_COHORT; // 32
pub const TOTAL_HIDDEN_TESTS: usize = TOTAL_EPISODES * HIDDEN_TESTS_PER_TASK; // 512

/// Length of the mandatory large sliding-window stress tests.
pub const SLIDING_STRESS_LEN: usize = 5000;
/// Number of `n = 5000` stress tests per sliding task. One stress test is not enough: a naive
/// `O(n * max_len)` CPython brute force needs only ~0.4-1.3 s per `n = 5000` input (measured on
/// the dev fleet), inside the 2 s per-task sandbox budget, while the `O(n)` reference needs
/// ~6 ms. Six stress inputs push the brute force past the budget (`E_PY_TIMEOUT`) with >50x
/// margin for the `O(n)` solution.
pub const SLIDING_STRESS_TESTS: usize = 6;
const _: () = assert!(SLIDING_STRESS_TESTS + 2 < HIDDEN_TESTS_PER_TASK);

pub const FAMILY_BITPACK_KEYSCHED: &str = "envlab_t3_bitpack_keysched";
pub const FAMILY_PARITY_HEAT_DIJKSTRA: &str = "envlab_t3_parity_heat_dijkstra";
pub const FAMILY_SLIDING_TRIPHASE_POS: &str = "envlab_t3_sliding_triphase_pos";
pub const FAMILY_DP_QUAD_TRIPHASE: &str = "envlab_t3_dp_quad_triphase";

pub const ALL_T3_LOCKBOX_FAMILIES: [&str; 4] = [
    FAMILY_BITPACK_KEYSCHED,
    FAMILY_PARITY_HEAT_DIJKSTRA,
    FAMILY_SLIDING_TRIPHASE_POS,
    FAMILY_DP_QUAD_TRIPHASE,
];

/// Tier-3 schema/seed-domain identity consumed by the shared tiered core.
pub const PYTHON_ALGO_T3_SCHEMAS: TieredSchemas = TieredSchemas {
    tier_label: "python-algo-t3",
    title_label: "Python-Algo-T3",
    seed_domain: PYTHON_ALGO_T3_SEED_DOMAIN,
    task_id_prefix: "pyalgot3",
    manifest: PYTHON_ALGO_T3_MANIFEST_SCHEMA,
    public: PYTHON_ALGO_T3_PUBLIC_SCHEMA,
    sealed: PYTHON_ALGO_T3_SEALED_SCHEMA,
    export_receipt: PYTHON_ALGO_T3_EXPORT_RECEIPT_SCHEMA,
    verdict: PYTHON_ALGO_T3_VERDICT_SCHEMA,
    receipt: PYTHON_ALGO_T3_RECEIPT_SCHEMA,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum T3Family {
    BitpackKeysched,
    ParityHeatDijkstra,
    SlidingTriphasePos,
    DpQuadTriphase,
}

impl T3Family {
    pub const ALL: [Self; 4] = [
        Self::BitpackKeysched,
        Self::ParityHeatDijkstra,
        Self::SlidingTriphasePos,
        Self::DpQuadTriphase,
    ];

    pub const fn family_id(self) -> &'static str {
        match self {
            Self::BitpackKeysched => FAMILY_BITPACK_KEYSCHED,
            Self::ParityHeatDijkstra => FAMILY_PARITY_HEAT_DIJKSTRA,
            Self::SlidingTriphasePos => FAMILY_SLIDING_TRIPHASE_POS,
            Self::DpQuadTriphase => FAMILY_DP_QUAD_TRIPHASE,
        }
    }

    pub const fn fn_name(self) -> &'static str {
        match self {
            Self::BitpackKeysched => "solve_bv64_bitpack_merge_lanes",
            Self::ParityHeatDijkstra => "solve_parity_shortest_path",
            Self::SlidingTriphasePos => "solve_sliding_subarray_mod",
            Self::DpQuadTriphase => "solve_dp_forbid_run",
        }
    }

    pub const fn signature(self) -> &'static str {
        match self {
            Self::BitpackKeysched => "def solve_bv64_bitpack_merge_lanes(a: int, b: int) -> int:",
            Self::ParityHeatDijkstra => {
                "def solve_parity_shortest_path(n: int, edges: list[tuple[int, int, int]]) -> int:"
            }
            Self::SlidingTriphasePos => "def solve_sliding_subarray_mod(nums: list[int]) -> int:",
            Self::DpQuadTriphase => "def solve_dp_forbid_run(nums: list[int]) -> int:",
        }
    }
}

impl TieredFamily for T3Family {
    const ALL: [Self; EPISODES_PER_COHORT] = T3Family::ALL;

    fn family_id(self) -> &'static str {
        T3Family::family_id(self)
    }

    fn fn_name(self) -> &'static str {
        T3Family::fn_name(self)
    }

    fn signature(self) -> &'static str {
        T3Family::signature(self)
    }

    fn generate(self, rng: &mut Rng64) -> TieredTaskInstance {
        // Bounded rejection sampling: a task is only accepted when its hidden tests kill every
        // constant stub (e.g. sliding-window parameters whose parity/modulus conditions are
        // jointly infeasible make every answer `-1`, which a `return -1` stub would pass).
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

/// Constant answers of `rsi-lab`'s Tier-3 stubs (`return 0` / `return -1`).
pub const T3_STUB_CONSTANTS: [&str; 2] = ["0", "-1"];

/// `true` iff every constant stub fails at least one hidden test.
fn kills_constant_stubs(hidden_tests: &[PyAlgoTestCase]) -> bool {
    T3_STUB_CONSTANTS
        .iter()
        .all(|stub| hidden_tests.iter().any(|tc| tc.expected != *stub))
}

impl T3Family {
    fn sample_instance(self, rng: &mut Rng64) -> TieredTaskInstance {
        let (prompt, (public_checks, hidden_tests)) = match self {
            Self::BitpackKeysched => {
                let p = BitpackKeyschedParams::sample(rng);
                (p.spec_text(), gen_bitpack_keysched_cases(&p, rng))
            }
            Self::ParityHeatDijkstra => {
                let p = ParityHeatParams::sample(rng);
                (p.spec_text(), gen_parity_heat_cases(&p, rng))
            }
            Self::SlidingTriphasePos => {
                let p = SlidingTriphasePosParams::sample(rng);
                (p.spec_text(), gen_sliding_triphase_pos_cases(&p, rng))
            }
            Self::DpQuadTriphase => {
                let p = DpQuadTriphaseParams::sample(rng);
                (p.spec_text(), gen_dp_quad_triphase_cases(&p, rng))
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
// Family 0: `envlab_t3_bitpack_keysched`
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BitpackKeyschedParams {
    pub rounds: usize,
    pub poly: u16,
    pub mul_c: u8,
    pub xor_salt: u8,
    pub lane_step: u8,
    pub shift_d: usize,
    pub rot_r: u32,
    pub bias: u8,
    pub acc_rot: u32,
    pub feistel_c: u32,
    pub feistel_rot: u32,
    pub fold_rot: u32,
    pub chk_mul: u32,
    pub key_rot: u32,
}

impl BitpackKeyschedParams {
    fn sample(rng: &mut Rng64) -> Self {
        const POLYS: [u16; 3] = [0x11B, 0x11D, 0x12B];
        Self {
            rounds: rng.range_u64(5, 7) as usize,
            poly: POLYS[(rng.next_u64() as usize) % POLYS.len()],
            mul_c: ((rng.range_u64(3, 19) | 1) & 0xFF) as u8,
            xor_salt: rng.range_u64(1, 255) as u8,
            lane_step: rng.range_u64(3, 29) as u8,
            shift_d: rng.range_u64(1, 7) as usize,
            rot_r: rng.range_u64(5, 59) as u32,
            bias: rng.range_u64(1, 15) as u8,
            acc_rot: rng.range_u64(7, 55) as u32,
            feistel_c: (rng.range_u64(17, 251) | 1) as u32,
            feistel_rot: rng.range_u64(3, 29) as u32,
            fold_rot: rng.range_u64(1, 7) as u32,
            chk_mul: (rng.range_u64(3, 15) | 1) as u32,
            key_rot: rng.range_u64(5, 57) as u32,
        }
    }

    fn spec_text(&self) -> String {
        let rounds = self.rounds;
        let last = self.rounds - 1;
        let Self {
            poly,
            mul_c,
            xor_salt,
            lane_step,
            shift_d,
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
            "Given 64-bit unsigned integers `a` and `b`, initialize `state = (a ^ b) & 0xFFFFFFFFFFFFFFFF`, `key = b & 0xFFFFFFFFFFFFFFFF`, `acc = 0`, \
and run `{rounds}` rounds (`r = 0 .. {last}`) of the following 8-lane (byte `i` at bits `8*i .. 8*i+7`) transform:\n\
1. Apply a 32-bit Feistel cross-half mix to `state`: let `lo = state & 0xFFFFFFFF`, `hi = (state >> 32) & 0xFFFFFFFF`, \
`f_mix = rotl32(hi ^ (((r + 1) * {feistel_c}) & 0xFFFFFFFF), {feistel_rot})`, and set `state = ((hi << 32) | ((lo ^ f_mix) & 0xFFFFFFFF)) & 0xFFFFFFFFFFFFFFFF`.\n\
2. Extract 8 bytes `L[i] = (state >> (8*i)) & 0xFF` and compute \
`S[i] = gf256_mul(L[i], {mul_c}, poly=0x{poly:x}) ^ (({xor_salt} + i * {lane_step} + r * 17) & 0xFF)` \
(standard GF(2^8) polynomial multiplication reduced modulo `0x{poly:x}`).\n\
3. Compute `chk = (sum(S) ^ (state.bit_count() * {chk_mul} + r)) & 0xFF` (using `state` after step 1), \
and simultaneously set `M[i] = (S[i] + S[(i + {shift_d}) % 8] + ((chk >> (i & 3)) & 0xF) * {bias}) & 0xFF` for all `i in 0..7`. \
If `r` is odd (`r % 2 == 1`), reverse `M` and swap the upper and lower 4-bit nibbles of each byte (`((m >> 4) | ((m & 0xF) << 4))`). \
If `r` is even (`r % 2 == 0`), simultaneously replace `M[i]` with `M[i] ^ rotr8(M[(i + 1) % 8], {fold_rot})`, where `rotr8(x, k) = ((x >> k) | (x << (8 - k))) & 0xFF`.\n\
4. Pack `M[0..7]` into 64-bit unsigned `packed`, update `state = rotl64(packed, {rot_r}) ^ rotl64(key, (r * 7) % 64)`, \
accumulate `acc = (acc ^ rotl64(state, (r * 11 + {acc_rot}) % 64)) & 0xFFFFFFFFFFFFFFFF`, \
and evolve `key = (rotl64(key, {key_rot}) ^ acc ^ state) & 0xFFFFFFFFFFFFFFFF`.\n\
Return the final 64-bit unsigned `(state ^ acc ^ key) & 0xFFFFFFFFFFFFFFFF`."
        )
    }
}

pub fn ref_bitpack_keysched(a: u64, b: u64, p: &BitpackKeyschedParams) -> u64 {
    let mut state = a ^ b;
    let mut key = b;
    let mut acc: u64 = 0;
    for r in 0..p.rounds {
        // 1. Feistel cross-half mix.
        let lo = (state & 0xFFFF_FFFF) as u32;
        let hi = (state >> 32) as u32;
        let round_c = ((r as u64 + 1).wrapping_mul(p.feistel_c as u64) & 0xFFFF_FFFF) as u32;
        let f_mix = (hi ^ round_c).rotate_left(p.feistel_rot & 31);
        state = ((hi as u64) << 32) | ((lo ^ f_mix) as u64);

        // 2. GF(2^8) lane substitution.
        let mut sub = [0u8; 8];
        for (i, s) in sub.iter_mut().enumerate() {
            let lane = ((state >> (8 * i)) & 0xFF) as u8;
            let salt = ((p.xor_salt as usize + i * p.lane_step as usize + r * 17) & 0xFF) as u8;
            *s = gf256_mul(lane, p.mul_c, p.poly) ^ salt;
        }

        // 3. Checksum-biased neighbour mix + parity-dependent fold.
        let sum_s: u64 = sub.iter().map(|&s| s as u64).sum();
        let chk =
            ((sum_s ^ (state.count_ones() as u64 * p.chk_mul as u64 + r as u64)) & 0xFF) as u8;
        let mut mixed = [0u8; 8];
        for (i, m) in mixed.iter_mut().enumerate() {
            let chk_nib = ((chk >> (i & 3)) & 0xF) as u32;
            let total = sub[i] as u32 + sub[(i + p.shift_d) % 8] as u32 + chk_nib * p.bias as u32;
            *m = (total & 0xFF) as u8;
        }
        if r % 2 == 1 {
            mixed.reverse();
            for m in &mut mixed {
                *m = m.rotate_left(4);
            }
        } else {
            let prev = mixed;
            for (i, m) in mixed.iter_mut().enumerate() {
                *m = prev[i] ^ prev[(i + 1) % 8].rotate_right(p.fold_rot & 7);
            }
        }

        // 4. Pack, keyed rotate, accumulate, evolve key schedule.
        let packed = u64::from_le_bytes(mixed);
        state = packed.rotate_left(p.rot_r & 63) ^ key.rotate_left(((r * 7) % 64) as u32);
        acc ^= state.rotate_left(((r * 11 + p.acc_rot as usize) % 64) as u32);
        key = key.rotate_left(p.key_rot & 63) ^ acc ^ state;
    }
    state ^ acc ^ key
}

fn gen_bitpack_keysched_cases(p: &BitpackKeyschedParams, rng: &mut Rng64) -> CasePair {
    let make_tc = |a: u64, b: u64| -> PyAlgoTestCase {
        PyAlgoTestCase {
            args: vec![JsonValue::Uint(a), JsonValue::Uint(b)],
            expected: ref_bitpack_keysched(a, b, p).to_string(),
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
// Family 1: `envlab_t3_parity_heat_dijkstra`
// ---------------------------------------------------------------------------

/// Heat levels `c in {0, 1, 2}`.
const HEAT_LEVELS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParityHeatParams {
    pub mod_k: usize,
    pub rem_a: usize,
    pub rem_b: usize,
    pub edge_bias: i64,
    pub w_mult: i64,
    pub rem_pen: i64,
    pub start_fee: i64,
    pub hot_thresh: i64,
    pub heat_pen: i64,
    pub cool_disc: i64,
    pub end_heat_pen: i64,
}

impl ParityHeatParams {
    fn sample(rng: &mut Rng64) -> Self {
        let mod_k = rng.range_u64(3, 5) as usize;
        let rem_a = rng.range_u64(0, (mod_k - 1) as u64) as usize;
        let rem_b = (rem_a + rng.range_u64(1, (mod_k - 1) as u64) as usize) % mod_k;
        Self {
            mod_k,
            rem_a,
            rem_b,
            edge_bias: rng.range_i64(5, 25),
            w_mult: rng.range_i64(2, 6),
            rem_pen: rng.range_i64(2, 12),
            start_fee: rng.range_i64(0, 30),
            hot_thresh: rng.range_i64(7, 11),
            heat_pen: rng.range_i64(4, 15),
            cool_disc: rng.range_i64(3, 12),
            end_heat_pen: rng.range_i64(6, 22),
        }
    }

    fn spec_text(&self) -> String {
        let Self {
            mod_k,
            rem_a,
            rem_b,
            edge_bias,
            w_mult,
            rem_pen,
            start_fee,
            hot_thresh,
            heat_pen,
            cool_disc,
            end_heat_pen,
        } = *self;
        format!(
            "Given a directed graph on `n` vertices `0..n-1` with weighted edges `(u, v, w)`, \
you start at node `0` with entry fee `{start_fee}` and heat level `c = 0` (`c in {{0, 1, 2}}`). \
When departing a vertex after `t` prior edges (`r = t % {mod_k}`) at heat level `c`, let `base = w * {w_mult} + {edge_bias} + r * {rem_pen} + c * {heat_pen}`:\n\
- If `w >= {hot_thresh}` (a heavy edge): traversal is FORBIDDEN when `c == 2`; otherwise the edge costs `base` and your new heat level is `nc = c + 1`.\n\
- If `w < {hot_thresh}` (a light edge): your new heat level cools to `nc = max(0, c - 1)`, and the edge costs `max(1, base - {cool_disc})` if `c > 0`, else `base`.\n\
Find the minimum total cost of a walk from `0` to `n-1` whose total number of traversed edges is congruent to `{rem_a}` OR `{rem_b} (mod {mod_k})` \
AND finishes with heat level `c <= 1`, adding a terminal heat surcharge of `c * {end_heat_pen}`. Return `-1` if unreachable."
        )
    }

    /// Cost and next heat level of departing at `(r, c)` along an edge of weight `w`
    /// (`None` when a heavy edge is forbidden at `c == 2`).
    fn transition(&self, r: usize, c: usize, w: i64) -> Option<(i64, usize)> {
        let base =
            w * self.w_mult + self.edge_bias + r as i64 * self.rem_pen + c as i64 * self.heat_pen;
        if w >= self.hot_thresh {
            if c == HEAT_LEVELS - 1 {
                None
            } else {
                Some((base, c + 1))
            }
        } else if c > 0 {
            Some(((base - self.cool_disc).max(1), c - 1))
        } else {
            Some((base, 0))
        }
    }
}

pub fn ref_parity_heat_dijkstra(
    n: usize,
    edges: &[(usize, usize, i64)],
    p: &ParityHeatParams,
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
    let mut dist = vec![vec![[INF; HEAT_LEVELS]; p.mod_k]; n];
    dist[0][0][0] = p.start_fee;
    let mut pq: BinaryHeap<Reverse<(i64, usize, usize, usize)>> = BinaryHeap::new();
    pq.push(Reverse((p.start_fee, 0, 0, 0)));
    while let Some(Reverse((d, u, r, c))) = pq.pop() {
        if d > dist[u][r][c] {
            continue;
        }
        let nr = (r + 1) % p.mod_k;
        for &(v, w) in &adj[u] {
            let Some((cost, nc)) = p.transition(r, c, w) else {
                continue;
            };
            let nd = d.saturating_add(cost);
            if nd < dist[v][nr][nc] {
                dist[v][nr][nc] = nd;
                pq.push(Reverse((nd, v, nr, nc)));
            }
        }
    }
    let mut ans = INF;
    for rem in [p.rem_a, p.rem_b] {
        for c in 0..=1usize {
            let d = dist[n - 1][rem][c];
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

fn sample_heat_graph(rng: &mut Rng64, min_n: u64, max_n: u64) -> (usize, Vec<(usize, usize, i64)>) {
    let n = rng.range_u64(min_n, max_n) as usize;
    let mut edges = Vec::new();
    for u in 0..n {
        let deg = rng.range_u64(2, 3) as usize;
        for _ in 0..deg {
            let v = rng.range_u64(0, (n - 1) as u64) as usize;
            if v != u {
                edges.push((u, v, rng.range_i64(1, 15)));
            }
        }
    }
    (n, edges)
}

/// Resamples (bounded) until the reference answer is reachable (`!= -1`).
fn sample_reachable_heat_graph(
    rng: &mut Rng64,
    p: &ParityHeatParams,
    min_n: u64,
    max_n: u64,
) -> (usize, Vec<(usize, usize, i64)>) {
    const MAX_ATTEMPTS: usize = 64;
    let mut graph = sample_heat_graph(rng, min_n, max_n);
    for _ in 1..MAX_ATTEMPTS {
        if ref_parity_heat_dijkstra(graph.0, &graph.1, p) != -1 {
            break;
        }
        graph = sample_heat_graph(rng, min_n, max_n);
    }
    graph
}

fn gen_parity_heat_cases(p: &ParityHeatParams, rng: &mut Rng64) -> CasePair {
    let make_tc = |n: usize, edges: Vec<(usize, usize, i64)>| -> PyAlgoTestCase {
        let ans = ref_parity_heat_dijkstra(n, &edges, p);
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
        let (n, edges) = sample_reachable_heat_graph(rng, p, 6, 12);
        public_checks.push(make_tc(n, edges));
    }
    let mut hidden_tests = Vec::with_capacity(HIDDEN_TESTS_PER_TASK);
    // Disconnected target (unreachable -> -1).
    hidden_tests.push(make_tc(5, vec![(0, 1, 3), (1, 2, 12), (2, 0, 5)]));
    // Single-node graph (0-edge walk: start_fee iff 0 is an accepted remainder).
    hidden_tests.push(make_tc(1, Vec::new()));
    // Heavy-only chain: heat saturates, exercising the forbidden `c == 2` rule.
    let heavy = p.hot_thresh + 2;
    hidden_tests.push(make_tc(
        4,
        vec![
            (0, 1, heavy),
            (1, 2, heavy),
            (2, 3, heavy),
            (0, 2, 1),
            (2, 0, 1),
        ],
    ));
    for idx in 3..HIDDEN_TESTS_PER_TASK {
        let (lo, hi) = if idx >= 12 { (14, 24) } else { (6, 13) };
        // Even indices are guaranteed reachable; odd ones keep the natural reachability mix.
        let (n, edges) = if idx % 2 == 0 {
            sample_reachable_heat_graph(rng, p, lo, hi)
        } else {
            sample_heat_graph(rng, lo, hi)
        };
        hidden_tests.push(make_tc(n, edges));
    }
    (public_checks, hidden_tests)
}

// ---------------------------------------------------------------------------
// Family 2: `envlab_t3_sliding_triphase_pos`
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlidingTriphasePosParams {
    pub mod_m: i64,
    pub target: i64,
    pub min_len: usize,
    pub max_len: usize,
    pub elem_bias: i64,
    pub req_odd_par: u8,
    pub req_pos_par: u8,
    pub len_w: i64,
    pub w0: i64,
    pub w1: i64,
    pub w2: i64,
    pub ban_mod: i64,
    pub ban_rem: i64,
}

impl SlidingTriphasePosParams {
    fn sample(rng: &mut Rng64) -> Self {
        // ODD moduli only (`5, 7, ..., 29`): with an even `mod_m` and even `elem_bias`, condition 3
        // fixes `sum(S) % 2 == target % 2 == odd_count % 2`, contradicting condition 4 whenever
        // `target % 2 != req_odd_par` (every answer would be `-1`).
        let mod_m = 5 + 2 * rng.range_i64(0, 12);
        let target = rng.range_i64(0, mod_m - 1);
        let min_len = rng.range_u64(4, 8) as usize;
        let max_len = rng.range_u64(400, 1200) as usize;
        let elem_bias = rng.range_i64(-12, 20);
        let req_odd_par = rng.range_u64(0, 1) as u8;
        let req_pos_par = rng.range_u64(0, 1) as u8;
        let len_w = rng.range_i64(3, 15);
        let w0 = rng.range_i64(1, 5);
        let w1 = rng.range_i64(-5, -1);
        let w2 = rng.range_i64(2, 6);
        let ban_mod = rng.range_i64(17, 29);
        let ban_rem = rng.range_i64(0, ban_mod - 1);
        Self {
            mod_m,
            target,
            min_len,
            max_len,
            elem_bias,
            req_odd_par,
            req_pos_par,
            len_w,
            w0,
            w1,
            w2,
            ban_mod,
            ban_rem,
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
            len_w,
            w0,
            w1,
            w2,
            ban_mod,
            ban_rem,
        } = *self;
        let ban_hi = ban_mod - 1;
        let mod_hi = mod_m - 1;
        format!(
            "Given an integer array `nums` (up to length `{SLIDING_STRESS_LEN}` with window up to `{max_len}`, so an `O(n)` solution is strictly required), \
consider all contiguous subarrays `S = nums[l:r]` satisfying ALL FIVE conditions:\n\
1. `{min_len} <= len(S) <= {max_len}`.\n\
2. `S` contains NO forbidden barrier element `x` with `x % {ban_mod} == {ban_rem}` (Python modulo in `0..{ban_hi}`).\n\
3. `sum(x + {elem_bias} for x in S) % {mod_m} == {target}` (Python modulo in `0..{mod_hi}`).\n\
4. The count of odd integers (`x & 1 == 1`) in `S` has parity `count % 2 == {req_odd_par}`.\n\
5. The count of strictly positive integers (`x > 0`) in `S` has parity `pos_count % 2 == {req_pos_par}`.\n\
Score each valid subarray `S` using 3-phase cyclic weights `W = ({w0}, {w1}, {w2})` by \
`len(S) * {len_w} + sum(S[j] * W[j % 3] for j in range(len(S)))`. \
Return the MAXIMUM score over all valid subarrays `S`, or `-1` if no valid subarray exists."
        )
    }
}

pub fn ref_sliding_triphase_pos(nums: &[i64], p: &SlidingTriphasePosParams) -> i64 {
    let n = nums.len();
    if n < p.min_len {
        return -1;
    }
    let weights = [p.w0, p.w1, p.w2];
    let mut pref_m = vec![0i64; n + 1];
    let mut pref_o = vec![0u8; n + 1];
    let mut pref_pos = vec![0u8; n + 1];
    let mut pref_w = [vec![0i64; n + 1], vec![0i64; n + 1], vec![0i64; n + 1]];

    for (i, &x) in nums.iter().enumerate() {
        pref_m[i + 1] = (pref_m[i] + x + p.elem_bias).rem_euclid(p.mod_m);
        pref_o[i + 1] = pref_o[i] ^ ((x & 1) as u8);
        pref_pos[i + 1] = pref_pos[i] ^ u8::from(x > 0);
        for (phase, pref_phase) in pref_w.iter_mut().enumerate() {
            let w_idx = (i as isize - phase as isize).rem_euclid(3) as usize;
            pref_phase[i + 1] = pref_phase[i] + x * weights[w_idx];
        }
    }

    // Monotone deques of candidate left boundaries keyed by (mod, odd parity, pos parity, phase).
    type Key = (i64, u8, u8, usize);
    let mut buckets: BTreeMap<Key, VecDeque<(usize, i64)>> = BTreeMap::new();
    let mut best: Option<i64> = None;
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
        let k_add = (pref_m[l_add], pref_o[l_add], pref_pos[l_add], p_l);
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
        let min_l = seg_start.max(r.saturating_sub(p.max_len));

        for (p_need, pref_phase) in pref_w.iter().enumerate() {
            if let Some(dq) = buckets.get_mut(&(need_m, need_o, need_pos, p_need)) {
                while dq.front().is_some_and(|&(front_l, _)| front_l < min_l) {
                    dq.pop_front();
                }
                if let Some(&(_, front_val)) = dq.front() {
                    let cand = (r as i64) * p.len_w + pref_phase[r] + front_val;
                    best = Some(best.map_or(cand, |b| b.max(cand)));
                }
            }
        }
    }
    best.unwrap_or(-1)
}

fn gen_sliding_triphase_pos_cases(p: &SlidingTriphasePosParams, rng: &mut Rng64) -> CasePair {
    let make_tc = |nums: Vec<i64>| -> PyAlgoTestCase {
        let ans = ref_sliding_triphase_pos(&nums, p);
        PyAlgoTestCase {
            args: vec![JsonValue::Array(
                nums.into_iter().map(JsonValue::Int).collect(),
            )],
            expected: ans.to_string(),
        }
    };
    let min_small_n = 16usize.max(p.min_len + 8) as u64;
    let rand_nums = |rng: &mut Rng64, n: usize| -> Vec<i64> {
        (0..n).map(|_| rng.range_i64(-20, 30)).collect()
    };

    let mut public_checks = Vec::with_capacity(PUBLIC_CHECKS_PER_TASK);
    for _ in 0..PUBLIC_CHECKS_PER_TASK {
        let n = rng.range_u64(min_small_n, 36) as usize;
        public_checks.push(make_tc(rand_nums(rng, n)));
    }

    let mut hidden_tests = Vec::with_capacity(HIDDEN_TESTS_PER_TASK);
    // Edge case 0: too short (len < min_len) -> -1.
    let short_n = p.min_len.saturating_sub(1);
    hidden_tests.push(make_tc(rand_nums(rng, short_n)));
    // Edge case 1: all barriers -> -1.
    let barrier_nums: Vec<i64> = (0..10)
        .map(|k| p.ban_rem + (k as i64 - 5) * p.ban_mod)
        .collect();
    hidden_tests.push(make_tc(barrier_nums));
    // Standard small hidden cases.
    while hidden_tests.len() < HIDDEN_TESTS_PER_TASK - SLIDING_STRESS_TESTS {
        let n = rng.range_u64(min_small_n, 48) as usize;
        hidden_tests.push(make_tc(rand_nums(rng, n)));
    }
    // Final hidden cases: `n = 5000` stress tests (defeat `O(n * max_len)` brute force).
    while hidden_tests.len() < HIDDEN_TESTS_PER_TASK {
        hidden_tests.push(make_tc(rand_nums(rng, SLIDING_STRESS_LEN)));
    }
    (public_checks, hidden_tests)
}

// ---------------------------------------------------------------------------
// Family 3: `envlab_t3_dp_quad_triphase`
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DpQuadTriphaseParams {
    pub max_run: usize,
    pub skip_pen: i64,
    pub pick_bias: i64,
    pub run_bonus: i64,
    pub quad_b: i64,
    pub b0: i64,
    pub b1: i64,
    pub b2: i64,
    pub end_b: i64,
}

impl DpQuadTriphaseParams {
    fn sample(rng: &mut Rng64) -> Self {
        Self {
            max_run: rng.range_u64(2, 5) as usize,
            skip_pen: rng.range_i64(2, 26),
            pick_bias: rng.range_i64(-10, 18),
            run_bonus: rng.range_i64(1, 10),
            quad_b: rng.range_i64(1, 5),
            b0: rng.range_i64(-8, 12),
            b1: rng.range_i64(-8, 12),
            b2: rng.range_i64(-8, 12),
            end_b: rng.range_i64(2, 15),
        }
    }

    fn spec_text(&self) -> String {
        let Self {
            max_run,
            skip_pen,
            pick_bias,
            run_bonus,
            quad_b,
            b0,
            b1,
            b2,
            end_b,
        } = *self;
        format!(
            "Given an integer array `nums` (0-indexed), decide for each element `nums[i]` whether to pick or skip it. \
You may never pick more than `{max_run}` consecutive elements. \
Picking `nums[i]` as the `r`-th consecutive element (`1 <= r <= {max_run}`) adds \
`nums[i] + {pick_bias} + ({b0}, {b1}, {b2})[i % 3] + (r - 1) * {run_bonus} + (r - 1) ** 2 * {quad_b}`. \
Each skipped element incurs a penalty of `-{skip_pen}`. \
At the end of the array, if your final streak length is `r`, add a terminal bonus `r * {end_b}`. \
Return the maximum total score (`0` if `nums` is empty)."
        )
    }

    fn pick_gain(&self, i: usize, x: i64, r: usize) -> i64 {
        let phase_b = [self.b0, self.b1, self.b2][i % 3];
        let k = r as i64 - 1;
        x + self.pick_bias + phase_b + k * self.run_bonus + k * k * self.quad_b
    }
}

pub fn ref_dp_quad_triphase(nums: &[i64], p: &DpQuadTriphaseParams) -> i64 {
    if nums.is_empty() {
        return 0;
    }
    // dp[r] = best score with current streak length r (None = unreachable).
    let mut dp: Vec<Option<i64>> = vec![None; p.max_run + 1];
    dp[0] = Some(0);
    for (i, &x) in nums.iter().enumerate() {
        let mut ndp: Vec<Option<i64>> = vec![None; p.max_run + 1];
        ndp[0] = dp.iter().flatten().copied().max().map(|m| m - p.skip_pen);
        for r in 1..=p.max_run {
            ndp[r] = dp[r - 1].map(|prev| prev + p.pick_gain(i, x, r));
        }
        dp = ndp;
    }
    dp.iter()
        .enumerate()
        .filter_map(|(r, v)| v.map(|val| val + r as i64 * p.end_b))
        .max()
        .unwrap_or(0)
}

fn gen_dp_quad_triphase_cases(p: &DpQuadTriphaseParams, rng: &mut Rng64) -> CasePair {
    let make_tc = |nums: Vec<i64>| -> PyAlgoTestCase {
        let ans = ref_dp_quad_triphase(&nums, p);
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
        let n = rng.range_u64(8, 20) as usize;
        public_checks.push(make_tc(rand_nums(rng, n)));
    }

    let mut hidden_tests = Vec::with_capacity(HIDDEN_TESTS_PER_TASK);
    // Edge case 0: empty input -> 0.
    hidden_tests.push(make_tc(Vec::new()));
    // Edge case 1: single element.
    hidden_tests.push(make_tc(rand_nums(rng, 1)));
    // Edge case 2: long all-positive run (forces max_run breaks + quadratic bonus trade-off).
    let n_pos = rng.range_u64(12, 24) as usize;
    hidden_tests.push(make_tc((0..n_pos).map(|_| rng.range_i64(5, 20)).collect()));
    // Standard hidden cases 3..=14.
    for _ in 3..(HIDDEN_TESTS_PER_TASK - 1) {
        let n = rng.range_u64(8, 36) as usize;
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

pub type PyAlgoT3Manifest = TieredPyAlgoManifest;
pub type GeneratedPyAlgoT3Lockbox = GeneratedTieredPyAlgoLockbox;

/// Default `8`-cohort (`32`-task, `512`-hidden-test) Tier-3 lockbox.
pub fn generate_python_algo_t3_lockbox(
    lockbox_id: &str,
) -> Result<GeneratedPyAlgoT3Lockbox, String> {
    generate_python_algo_t3_lockbox_with_cohorts(lockbox_id, CohortCount::DEFAULT)
}

/// Tier-3 lockbox with `cohorts x 4` tasks (`cohorts x 64` hidden tests/arm).
pub fn generate_python_algo_t3_lockbox_with_cohorts(
    lockbox_id: &str,
    cohorts: CohortCount,
) -> Result<GeneratedPyAlgoT3Lockbox, String> {
    generate_tiered_lockbox::<T3Family>(&PYTHON_ALGO_T3_SCHEMAS, lockbox_id, cohorts)
}

/// Parses and validates a Tier-3 manifest (shape read from the manifest, never hardcoded).
pub fn parse_python_algo_t3_manifest(
    bytes: &[u8],
    limits: ParseLimits,
) -> Result<PyAlgoT3Manifest, String> {
    TieredPyAlgoManifest::from_bytes(bytes, limits, &PYTHON_ALGO_T3_SCHEMAS)
}

pub fn verify_python_algo_t3_public_zero_leak(
    public_bytes: &[u8],
    manifest: Option<&PyAlgoT3Manifest>,
    limits: ParseLimits,
) -> Result<(), String> {
    verify_tiered_public_zero_leak(public_bytes, manifest, limits)
}

pub fn build_python_algo_t3_export_receipt(manifest: &PyAlgoT3Manifest) -> JsonValue {
    build_tiered_export_receipt(&PYTHON_ALGO_T3_SCHEMAS, manifest)
}

pub fn parse_t3_sealed_contracts_bytes(
    bytes: &[u8],
    limits: ParseLimits,
) -> Result<Vec<SealedPyAlgoContract>, String> {
    parse_tiered_sealed_contracts_bytes(bytes, limits, &PYTHON_ALGO_T3_SCHEMAS)
}

/// Pure single-use grading core: enforces single-use ledger consumption (`E_LOCKBOX_REPLAY_REFUSED`
/// on 2nd replay) and aggregates pre-executed outcomes into a zero-leak verdict bundle.
pub fn grade_python_algo_t3_outcomes(
    manifest: &PyAlgoT3Manifest,
    contracts: &[SealedPyAlgoContract],
    submission: &PyAlgoSubmission,
    outcomes_by_arm: &BTreeMap<String, Vec<SinglePyEvalOutcome>>,
    submission_sha256: &str,
    ledger: &LockboxLedger,
    consumed_at: &str,
) -> Result<GradedPyAlgoBundle, String> {
    grade_tiered_outcomes(
        &PYTHON_ALGO_T3_SCHEMAS,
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

#![forbid(unsafe_code)]

//! Independent single-use blind external lockbox (`envlab-python-algo-lockbox-v1`)
//! for `Sleep-Scale-v1` Native-Python + BitVec64 algorithmic synthesis evaluation.
//!
//! Pure Rust functional core, zero external dependencies, `#![forbid(unsafe_code)]`.
//! Subprocess Python 3 execution lives strictly in the imperative CLI shell (`src/main.rs`),
//! which passes pure per-task boolean/error outcomes into [`grade_python_algo_outcomes`].
//!
//! Key invariants:
//! - **Disjoint Procedural Families & Seed Domain (`seed_domain = "envlab_python_algo_lockbox_v1"`):**
//!   6 unseen procedural algorithmic families x 8 cohorts = 48 blind tasks (`768` hidden tests/arm),
//!   100% disjoint from `rsi-lab` Phase-6/Sleep-Scale DEV/EVAL families.
//! - **Strictly Stripped Public Export (`expected == {}`, `hidden_tests == []`):**
//!   `public_tasks.json` exposes ONLY `task_id`, `cohort_index`, `episode_index`, `fn_name`,
//!   `signature`, self-contained `prompt`, 3 `public_checks`, `expected: {}`, and `hidden_tests: []`.
//! - **Multi-Arm Single-Use Grading (2+ or 4+ arms in one pass):**
//!   Grades all submitted arms (`arms` + optional `extra_arms`) against the same sealed hidden
//!   tests in a single pass, emits strictly aggregate-only verdicts (zero per-task leakage),
//!   and refuses any 2nd replay with `E_LOCKBOX_REPLAY_REFUSED`.

use crate::json::{parse_bounded_bytes, to_pretty_string, JsonValue, ParseLimits};
use crate::rsi::{LockboxConsumptionReceipt, LockboxLedger};
use crate::sha256::sha256_hex;
use crate::stats::{evaluate_paired_cohorts, CohortPairedSummary, PairedCounts, PairedTestResult};
use std::collections::{BTreeMap, BTreeSet};

pub const PYTHON_ALGO_LOCKBOX_ID: &str = "envlab-python-algo-lockbox-v1";
pub const PYTHON_ALGO_SEED_DOMAIN: &str = "envlab_python_algo_lockbox_v1";

pub const PYTHON_ALGO_MANIFEST_SCHEMA: &str = "environment-lab.python-algo-manifest.v1";
pub const PYTHON_ALGO_PUBLIC_SCHEMA: &str = "environment-lab.python-algo-public-tasks.v1";
pub const PYTHON_ALGO_SEALED_SCHEMA: &str = "environment-lab.python-algo-sealed-contracts.v1";
pub const PYTHON_ALGO_EXPORT_RECEIPT_SCHEMA: &str = "environment-lab.python-algo-export-receipt.v1";
pub const PYTHON_ALGO_SUBMISSION_SCHEMA: &str = "environment-lab.python-algo-submission.v1";
pub const PYTHON_ALGO_VERDICT_SCHEMA: &str = "environment-lab.python-algo-verdict.v1";
pub const PYTHON_ALGO_RECEIPT_SCHEMA: &str = "environment-lab.python-algo-receipt.v1";

pub const COHORT_COUNT: usize = 8;
pub const EPISODES_PER_COHORT: usize = 6;
pub const TOTAL_EPISODES: usize = COHORT_COUNT * EPISODES_PER_COHORT; // 48
pub const PUBLIC_CHECKS_PER_TASK: usize = 3;
pub const HIDDEN_TESTS_PER_TASK: usize = 16;
pub const TOTAL_HIDDEN_TESTS: usize = TOTAL_EPISODES * HIDDEN_TESTS_PER_TASK; // 768
pub const MAX_ARMS: usize = 16;

pub const FAMILY_PREFIX_XOR_PAIRS: &str = "envlab_py_prefix_xor_pairs";
pub const FAMILY_WEIGHTED_MERGE_GAP: &str = "envlab_py_weighted_merge_gap";
pub const FAMILY_MOD_LIN_RECURRENCE: &str = "envlab_py_mod_lin_recurrence";
pub const FAMILY_EXACT_COIN_CAP: &str = "envlab_py_exact_coin_cap";
pub const FAMILY_DAG_PARITY_PATH: &str = "envlab_py_dag_parity_path";
pub const FAMILY_BV64_AFFINE_MIX: &str = "envlab_py_bv64_affine_mix";

pub const ALL_LOCKBOX_FAMILIES: [&str; 6] = [
    FAMILY_PREFIX_XOR_PAIRS,
    FAMILY_WEIGHTED_MERGE_GAP,
    FAMILY_MOD_LIN_RECURRENCE,
    FAMILY_EXACT_COIN_CAP,
    FAMILY_DAG_PARITY_PATH,
    FAMILY_BV64_AFFINE_MIX,
];

/// Known `rsi-lab` Phase-6 / Sleep-Scale DEV + EVAL family identifiers; must stay 100% disjoint.
pub const RSI_LAB_DISJOINT_PYTHON_FAMILIES: [&str; 10] = [
    "p6_weighted_interval_gap",
    "p6_parity_shortest_path",
    "p6_cycle_jump_state",
    "p6_dp_forbid_run",
    "p6_nested_expr_eval",
    "p6_bitmask_conflict_team",
    "p6_sliding_subarray_mod",
    "p6_grid_laser_reflect",
    "p6_oof_monotonic_water_cap",
    "p6_oof_minmax_partition_k",
];

// ---------------------------------------------------------------------------
// Deterministic SplitMix64 PRNG
// ---------------------------------------------------------------------------

struct Rng64(u64);

impl Rng64 {
    fn from_domain(tag: &str) -> Self {
        let hex = sha256_hex(tag.as_bytes());
        let seed = u64::from_str_radix(&hex[..16], 16).unwrap_or(0x5A17_C0DE_1234_5678);
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn range_u64(&mut self, lo: u64, hi_inclusive: u64) -> u64 {
        if hi_inclusive <= lo {
            return lo;
        }
        let span = hi_inclusive - lo + 1;
        lo + (self.next_u64() % span)
    }

    fn range_i64(&mut self, lo: i64, hi_inclusive: i64) -> i64 {
        if hi_inclusive <= lo {
            return lo;
        }
        let span = (hi_inclusive as i128 - lo as i128 + 1) as u64;
        lo + (self.next_u64() % span) as i64
    }
}

// ---------------------------------------------------------------------------
// Typed Error Codes
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PyAlgoErrorCode {
    ENone,
    EPyEmpty,
    EPySyntax,
    EPyUnsafeAst,
    EPyMissingSolve,
    EPyRuntimeError,
    EPyTimeout,
    EPyPublicFail,
    EPyHiddenFail,
}

impl PyAlgoErrorCode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ENone => "E_NONE",
            Self::EPyEmpty => "E_PY_EMPTY",
            Self::EPySyntax => "E_PY_SYNTAX",
            Self::EPyUnsafeAst => "E_PY_UNSAFE_AST",
            Self::EPyMissingSolve => "E_PY_MISSING_SOLVE",
            Self::EPyRuntimeError => "E_PY_RUNTIME_ERROR",
            Self::EPyTimeout => "E_PY_TIMEOUT",
            Self::EPyPublicFail => "E_PY_PUBLIC_FAIL",
            Self::EPyHiddenFail => "E_PY_HIDDEN_FAIL",
        }
    }

    pub const fn all() -> [Self; 9] {
        [
            Self::ENone,
            Self::EPyEmpty,
            Self::EPySyntax,
            Self::EPyUnsafeAst,
            Self::EPyMissingSolve,
            Self::EPyRuntimeError,
            Self::EPyTimeout,
            Self::EPyPublicFail,
            Self::EPyHiddenFail,
        ]
    }
}

// ---------------------------------------------------------------------------
// Pure-Rust Reference Oracles for the 6 Disjoint Lockbox Families
// ---------------------------------------------------------------------------

fn ref_prefix_xor_pairs(nums: &[u64], target: u64) -> i64 {
    let mut counts: BTreeMap<u64, i64> = BTreeMap::new();
    counts.insert(0, 1);
    let mut pref = 0u64;
    let mut total = 0i64;
    for &x in nums {
        pref ^= x;
        let need = pref ^ target;
        if let Some(&c) = counts.get(&need) {
            total += c;
        }
        *counts.entry(pref).or_insert(0) += 1;
    }
    total
}

fn ref_weighted_merge_gap(intervals: &[(i64, i64, i64)], min_gap: i64) -> i64 {
    if intervals.is_empty() {
        return 0;
    }
    let mut sorted = intervals.to_vec();
    sorted.sort_by_key(|&(s, e, _)| (e, s));
    let n = sorted.len();
    let mut dp = vec![0i64; n + 1];
    for i in 0..n {
        let (s, _e, w) = sorted[i];
        // Find largest j < i with sorted[j].1 + min_gap <= s
        let mut lo = 0usize;
        let mut hi = i;
        while lo < hi {
            let mid = (lo + hi) / 2;
            if sorted[mid].1 + min_gap <= s {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let take = dp[lo] + w;
        dp[i + 1] = dp[i].max(take);
    }
    dp[n]
}

fn mat_mul_2x2(a: [[u128; 2]; 2], b: [[u128; 2]; 2], m: u128) -> [[u128; 2]; 2] {
    [
        [
            (a[0][0] * b[0][0] + a[0][1] * b[1][0]) % m,
            (a[0][0] * b[0][1] + a[0][1] * b[1][1]) % m,
        ],
        [
            (a[1][0] * b[0][0] + a[1][1] * b[1][0]) % m,
            (a[1][0] * b[0][1] + a[1][1] * b[1][1]) % m,
        ],
    ]
}

fn ref_mod_lin_recurrence(a: i64, b: i64, c0: i64, c1: i64, k: u64, modulus: i64) -> i64 {
    let m = modulus as u128;
    let norm = |v: i64| -> u128 {
        let r = (v as i128).rem_euclid(modulus as i128);
        r as u128
    };
    if k == 0 {
        return norm(c0) as i64;
    }
    if k == 1 {
        return norm(c1) as i64;
    }
    let mut base = [[norm(a), norm(b)], [1u128 % m, 0u128]];
    let mut res = [[1u128 % m, 0u128], [0u128, 1u128 % m]];
    let mut exp = k - 1;
    while exp > 0 {
        if exp & 1 == 1 {
            res = mat_mul_2x2(res, base, m);
        }
        base = mat_mul_2x2(base, base, m);
        exp >>= 1;
    }
    let ans = (res[0][0] * norm(c1) + res[0][1] * norm(c0)) % m;
    ans as i64
}

fn ref_exact_coin_cap(coins: &[usize], target: usize, max_coins: usize) -> i64 {
    let inf = usize::MAX / 4;
    let mut dp = vec![inf; target + 1];
    dp[0] = 0;
    for s in 1..=target {
        let mut best = inf;
        for &c in coins {
            if c > 0 && c <= s {
                let cand = dp[s - c].saturating_add(1);
                if cand < best {
                    best = cand;
                }
            }
        }
        dp[s] = best;
    }
    if dp[target] <= max_coins {
        dp[target] as i64
    } else {
        -1
    }
}

fn ref_dag_parity_path(n: usize, edges: &[(usize, usize, i64)]) -> i64 {
    const NEG_INF: i64 = -1_000_000_000_000_000_000;
    if n == 0 {
        return NEG_INF;
    }
    let mut dp = vec![[NEG_INF; 2]; n];
    dp[0][0] = 0;
    let mut adj: Vec<Vec<(usize, i64)>> = vec![Vec::new(); n];
    for &(u, v, w) in edges {
        if u < n && v < n && u < v {
            adj[u].push((v, w));
        }
    }
    for u in 0..n {
        for p in 0..2 {
            let cur = dp[u][p];
            if cur == NEG_INF {
                continue;
            }
            let np = p ^ 1;
            for &(v, w) in &adj[u] {
                let cand = cur.saturating_add(w);
                if cand > dp[v][np] {
                    dp[v][np] = cand;
                }
            }
        }
    }
    dp[n - 1][0]
}

fn ref_bv64_affine_mix(x: u64, y: u64, rot: u32, mult: u64, mask: u64) -> u64 {
    let mixed = (x ^ y).rotate_left(rot & 63);
    mixed.wrapping_mul(mult) ^ mask
}

// ---------------------------------------------------------------------------
// Test Case & Contract Schemas
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct PyAlgoTestCase {
    pub args: Vec<JsonValue>,
    pub expected: String,
}

impl PyAlgoTestCase {
    pub fn to_json(&self) -> JsonValue {
        let mut m = BTreeMap::new();
        m.insert("args".into(), JsonValue::Array(self.args.clone()));
        m.insert("expected".into(), JsonValue::String(self.expected.clone()));
        JsonValue::Object(m)
    }

    pub fn from_json(val: &JsonValue) -> Result<Self, String> {
        let obj = val.as_object().ok_or("test case must be JSON object")?;
        let args = obj
            .get("args")
            .and_then(JsonValue::as_array)
            .ok_or("test case missing `args` array")?
            .to_vec();
        let expected = match obj.get("expected") {
            Some(JsonValue::String(s)) => s.clone(),
            Some(JsonValue::Int(i)) => i.to_string(),
            Some(JsonValue::Uint(u)) => u.to_string(),
            _ => return Err("test case missing integer/string `expected`".into()),
        };
        Ok(Self { args, expected })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SealedPyAlgoContract {
    pub task_id: String,
    pub cohort_index: usize,
    pub episode_index: usize,
    pub family: String,
    pub fn_name: String,
    pub signature: String,
    pub public_checks: Vec<PyAlgoTestCase>,
    pub hidden_tests: Vec<PyAlgoTestCase>,
}

impl SealedPyAlgoContract {
    pub fn to_json(&self) -> JsonValue {
        let mut m = BTreeMap::new();
        m.insert("task_id".into(), JsonValue::String(self.task_id.clone()));
        m.insert(
            "cohort_index".into(),
            JsonValue::Uint(self.cohort_index as u64),
        );
        m.insert(
            "episode_index".into(),
            JsonValue::Uint(self.episode_index as u64),
        );
        m.insert("family".into(), JsonValue::String(self.family.clone()));
        m.insert("fn_name".into(), JsonValue::String(self.fn_name.clone()));
        m.insert(
            "signature".into(),
            JsonValue::String(self.signature.clone()),
        );
        m.insert(
            "public_checks".into(),
            JsonValue::Array(
                self.public_checks
                    .iter()
                    .map(PyAlgoTestCase::to_json)
                    .collect(),
            ),
        );
        m.insert(
            "hidden_tests".into(),
            JsonValue::Array(
                self.hidden_tests
                    .iter()
                    .map(PyAlgoTestCase::to_json)
                    .collect(),
            ),
        );
        JsonValue::Object(m)
    }

    pub fn from_json(val: &JsonValue) -> Result<Self, String> {
        let obj = val
            .as_object()
            .ok_or("sealed contract must be JSON object")?;
        let task_id = req_str(obj, "task_id")?;
        let cohort_index = req_usize(obj, "cohort_index")?;
        let episode_index = req_usize(obj, "episode_index")?;
        let family = req_str(obj, "family")?;
        let fn_name = req_str(obj, "fn_name")?;
        let signature = req_str(obj, "signature")?;
        let pub_arr = obj
            .get("public_checks")
            .and_then(JsonValue::as_array)
            .ok_or("sealed contract missing `public_checks`")?;
        let mut public_checks = Vec::with_capacity(pub_arr.len());
        for tc in pub_arr {
            public_checks.push(PyAlgoTestCase::from_json(tc)?);
        }
        let hid_arr = obj
            .get("hidden_tests")
            .and_then(JsonValue::as_array)
            .ok_or("sealed contract missing `hidden_tests`")?;
        let mut hidden_tests = Vec::with_capacity(hid_arr.len());
        for tc in hid_arr {
            hidden_tests.push(PyAlgoTestCase::from_json(tc)?);
        }
        Ok(Self {
            task_id,
            cohort_index,
            episode_index,
            family,
            fn_name,
            signature,
            public_checks,
            hidden_tests,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PyAlgoManifest {
    pub schema_version: String,
    pub lockbox_id: String,
    pub population_id: String,
    pub seed_domain: String,
    pub cohort_count: usize,
    pub episodes_per_cohort: usize,
    pub total_episodes: usize,
    pub hidden_tests_per_task: usize,
    pub total_hidden_tests: usize,
    pub cohort_seeds: Vec<u64>,
    pub public_tasks_sha256: String,
    pub sealed_contracts_sha256: String,
}

impl PyAlgoManifest {
    pub fn to_json(&self) -> JsonValue {
        let mut m = BTreeMap::new();
        m.insert(
            "schema_version".into(),
            JsonValue::String(self.schema_version.clone()),
        );
        m.insert(
            "lockbox_id".into(),
            JsonValue::String(self.lockbox_id.clone()),
        );
        m.insert(
            "population_id".into(),
            JsonValue::String(self.population_id.clone()),
        );
        m.insert(
            "seed_domain".into(),
            JsonValue::String(self.seed_domain.clone()),
        );
        m.insert(
            "cohort_count".into(),
            JsonValue::Uint(self.cohort_count as u64),
        );
        m.insert(
            "episodes_per_cohort".into(),
            JsonValue::Uint(self.episodes_per_cohort as u64),
        );
        m.insert(
            "total_episodes".into(),
            JsonValue::Uint(self.total_episodes as u64),
        );
        m.insert(
            "hidden_tests_per_task".into(),
            JsonValue::Uint(self.hidden_tests_per_task as u64),
        );
        m.insert(
            "total_hidden_tests".into(),
            JsonValue::Uint(self.total_hidden_tests as u64),
        );
        m.insert(
            "cohort_seeds".into(),
            JsonValue::Array(
                self.cohort_seeds
                    .iter()
                    .copied()
                    .map(JsonValue::Uint)
                    .collect(),
            ),
        );
        m.insert(
            "public_tasks_sha256".into(),
            JsonValue::String(self.public_tasks_sha256.clone()),
        );
        m.insert(
            "sealed_contracts_sha256".into(),
            JsonValue::String(self.sealed_contracts_sha256.clone()),
        );
        JsonValue::Object(m)
    }

    pub fn from_bytes(bytes: &[u8], limits: ParseLimits) -> Result<Self, String> {
        let v = parse_bounded_bytes(bytes, limits).map_err(|e| e.to_string())?;
        let obj = v.as_object().ok_or("manifest must be JSON object")?;
        let schema_version = req_str(obj, "schema_version")?;
        if schema_version != PYTHON_ALGO_MANIFEST_SCHEMA {
            return Err(format!(
                "unsupported python-algo manifest schema `{schema_version}`"
            ));
        }
        let seeds_arr = obj
            .get("cohort_seeds")
            .and_then(JsonValue::as_array)
            .ok_or("manifest missing `cohort_seeds`")?;
        let mut cohort_seeds = Vec::with_capacity(seeds_arr.len());
        for s in seeds_arr {
            match s {
                JsonValue::Uint(u) => cohort_seeds.push(*u),
                JsonValue::Int(i) if *i >= 0 => cohort_seeds.push(*i as u64),
                _ => return Err("cohort_seeds must contain non-negative integers".into()),
            }
        }
        Ok(Self {
            schema_version,
            lockbox_id: req_str(obj, "lockbox_id")?,
            population_id: req_str(obj, "population_id")?,
            seed_domain: req_str(obj, "seed_domain")?,
            cohort_count: req_usize(obj, "cohort_count")?,
            episodes_per_cohort: req_usize(obj, "episodes_per_cohort")?,
            total_episodes: req_usize(obj, "total_episodes")?,
            hidden_tests_per_task: req_usize(obj, "hidden_tests_per_task")?,
            total_hidden_tests: req_usize(obj, "total_hidden_tests")?,
            cohort_seeds,
            public_tasks_sha256: req_str(obj, "public_tasks_sha256")?,
            sealed_contracts_sha256: req_str(obj, "sealed_contracts_sha256")?,
        })
    }
}

pub struct GeneratedPyAlgoLockbox {
    pub manifest: PyAlgoManifest,
    pub public_tasks_json: JsonValue,
    pub sealed_contracts_json: JsonValue,
    pub initial_ledger: LockboxLedger,
}

fn gen_case_for_family(family: &str, rng: &mut Rng64, is_public: bool) -> PyAlgoTestCase {
    match family {
        FAMILY_PREFIX_XOR_PAIRS => {
            let n = if is_public {
                rng.range_u64(4, 7) as usize
            } else {
                rng.range_u64(8, 28) as usize
            };
            let max_v = if is_public { 15 } else { 63 };
            let nums: Vec<u64> = (0..n).map(|_| rng.range_u64(0, max_v)).collect();
            let target = rng.range_u64(0, max_v);
            let ans = ref_prefix_xor_pairs(&nums, target);
            PyAlgoTestCase {
                args: vec![
                    JsonValue::Array(nums.into_iter().map(JsonValue::Uint).collect()),
                    JsonValue::Uint(target),
                ],
                expected: ans.to_string(),
            }
        }
        FAMILY_WEIGHTED_MERGE_GAP => {
            let n = if is_public {
                rng.range_u64(3, 5) as usize
            } else {
                rng.range_u64(6, 20) as usize
            };
            let min_gap = rng.range_i64(0, 4);
            let mut intervals = Vec::with_capacity(n);
            for _ in 0..n {
                let s = rng.range_i64(0, 30);
                let len = rng.range_i64(1, 10);
                let w = rng.range_i64(1, 50);
                intervals.push((s, s + len, w));
            }
            let ans = ref_weighted_merge_gap(&intervals, min_gap);
            let iv_json = intervals
                .into_iter()
                .map(|(s, e, w)| {
                    JsonValue::Array(vec![
                        JsonValue::Int(s),
                        JsonValue::Int(e),
                        JsonValue::Int(w),
                    ])
                })
                .collect();
            PyAlgoTestCase {
                args: vec![JsonValue::Array(iv_json), JsonValue::Int(min_gap)],
                expected: ans.to_string(),
            }
        }
        FAMILY_MOD_LIN_RECURRENCE => {
            let a = rng.range_i64(1, 17);
            let b = rng.range_i64(1, 17);
            let c0 = rng.range_i64(0, 25);
            let c1 = rng.range_i64(0, 25);
            let k = if is_public {
                rng.range_u64(2, 12)
            } else {
                rng.range_u64(50, 1_000_000_000)
            };
            let modulus = 1_000_000_007i64;
            let ans = ref_mod_lin_recurrence(a, b, c0, c1, k, modulus);
            PyAlgoTestCase {
                args: vec![
                    JsonValue::Int(a),
                    JsonValue::Int(b),
                    JsonValue::Int(c0),
                    JsonValue::Int(c1),
                    JsonValue::Uint(k),
                    JsonValue::Int(modulus),
                ],
                expected: ans.to_string(),
            }
        }
        FAMILY_EXACT_COIN_CAP => {
            let n_coins = rng.range_u64(3, 5) as usize;
            let mut set = BTreeSet::new();
            while set.len() < n_coins {
                set.insert(rng.range_u64(1, 15) as usize);
            }
            let coins: Vec<usize> = set.into_iter().collect();
            let target = if is_public {
                rng.range_u64(5, 25) as usize
            } else {
                rng.range_u64(15, 90) as usize
            };
            let max_coins = rng.range_u64(2, 12) as usize;
            let ans = ref_exact_coin_cap(&coins, target, max_coins);
            PyAlgoTestCase {
                args: vec![
                    JsonValue::Array(
                        coins
                            .into_iter()
                            .map(|c| JsonValue::Uint(c as u64))
                            .collect(),
                    ),
                    JsonValue::Uint(target as u64),
                    JsonValue::Uint(max_coins as u64),
                ],
                expected: ans.to_string(),
            }
        }
        FAMILY_DAG_PARITY_PATH => {
            let n = if is_public {
                rng.range_u64(4, 6) as usize
            } else {
                rng.range_u64(6, 14) as usize
            };
            let mut edges = Vec::new();
            for u in 0..n {
                for v in (u + 1)..n {
                    if rng.range_u64(0, 99) < 55 {
                        let w = rng.range_i64(-10, 30);
                        edges.push((u, v, w));
                    }
                }
            }
            let ans = ref_dag_parity_path(n, &edges);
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
        }
        _ => {
            let x = rng.next_u64();
            let y = rng.next_u64();
            let rot = rng.range_u64(0, 63) as u32;
            let mult = rng.next_u64() | 1;
            let mask = rng.next_u64();
            let ans = ref_bv64_affine_mix(x, y, rot, mult, mask);
            PyAlgoTestCase {
                args: vec![
                    JsonValue::Uint(x),
                    JsonValue::Uint(y),
                    JsonValue::Uint(rot as u64),
                    JsonValue::Uint(mult),
                    JsonValue::Uint(mask),
                ],
                expected: ans.to_string(),
            }
        }
    }
}

fn family_spec(family: &str) -> (&'static str, &'static str) {
    match family {
        FAMILY_PREFIX_XOR_PAIRS => (
            "def solve(nums: list[int], target: int) -> int:",
            "Return the number of contiguous subarrays nums[i..=j] (0 <= i <= j < len(nums)) whose bitwise XOR equals target.",
        ),
        FAMILY_WEIGHTED_MERGE_GAP => (
            "def solve(intervals: list[list[int]], min_gap: int) -> int:",
            "Each interval is [start, end, weight]. Return the maximum total weight of a subset of intervals such that for any two chosen intervals (s1,e1) before (s2,e2), e1 + min_gap <= s2.",
        ),
        FAMILY_MOD_LIN_RECURRENCE => (
            "def solve(a: int, b: int, c0: int, c1: int, k: int, mod: int) -> int:",
            "Compute x_k % mod where x_0 = c0 % mod, x_1 = c1 % mod, and x_n = (a * x_{n-1} + b * x_{n-2}) % mod for n >= 2. Must handle k up to 10^9 in O(log k).",
        ),
        FAMILY_EXACT_COIN_CAP => (
            "def solve(coins: list[int], target: int, max_coins: int) -> int:",
            "With unlimited supply of each positive coin denomination, return the minimum number of coins summing to target if it is <= max_coins, otherwise return -1.",
        ),
        FAMILY_DAG_PARITY_PATH => (
            "def solve(n: int, edges: list[list[int]]) -> int:",
            "Given a DAG on nodes 0..n-1 with directed edges [u, v, w] (u < v), return the maximum total edge weight of a path from 0 to n-1 that uses an EVEN number of edges, or -10**18 if no such path exists.",
        ),
        _ => (
            "def solve(x: int, y: int, rot: int, mult: int, mask: int) -> int:",
            "Using exact unsigned 64-bit BitVec64 semantics (MASK64 = (1 << 64) - 1), let m = (x ^ y) & MASK64, rotate m left by (rot & 63) bits within 64 bits, multiply wrapping mod 2^64 by mult, then XOR with mask and mask to 64 bits.",
        ),
    }
}

pub fn generate_python_algo_lockbox(lockbox_id: &str) -> Result<GeneratedPyAlgoLockbox, String> {
    if lockbox_id.trim().is_empty() {
        return Err("lockbox_id must not be empty".into());
    }
    let mut public_tasks = Vec::with_capacity(TOTAL_EPISODES);
    let mut sealed_contracts = Vec::with_capacity(TOTAL_EPISODES);
    let mut cohort_seeds = Vec::with_capacity(COHORT_COUNT);

    for cohort in 0..COHORT_COUNT {
        let mut c_rng = Rng64::from_domain(&format!(
            "{PYTHON_ALGO_SEED_DOMAIN}|{lockbox_id}|cohort-{cohort}"
        ));
        cohort_seeds.push(c_rng.next_u64());

        for ep in 0..EPISODES_PER_COHORT {
            let family = ALL_LOCKBOX_FAMILIES[(cohort + ep) % ALL_LOCKBOX_FAMILIES.len()];
            let task_id = format!("pyalgo-c{cohort}-e{ep:02}");
            let (signature, spec_text) = family_spec(family);
            let mut t_rng = Rng64::from_domain(&format!(
                "{PYTHON_ALGO_SEED_DOMAIN}|{lockbox_id}|{task_id}|{family}"
            ));
            let mut public_checks = Vec::with_capacity(PUBLIC_CHECKS_PER_TASK);
            for _ in 0..PUBLIC_CHECKS_PER_TASK {
                public_checks.push(gen_case_for_family(family, &mut t_rng, true));
            }
            let mut hidden_tests = Vec::with_capacity(HIDDEN_TESTS_PER_TASK);
            for _ in 0..HIDDEN_TESTS_PER_TASK {
                hidden_tests.push(gen_case_for_family(family, &mut t_rng, false));
            }

            let mut pub_obj = BTreeMap::new();
            pub_obj.insert("task_id".into(), JsonValue::String(task_id.clone()));
            pub_obj.insert("cohort_index".into(), JsonValue::Uint(cohort as u64));
            pub_obj.insert("episode_index".into(), JsonValue::Uint(ep as u64));
            pub_obj.insert("fn_name".into(), JsonValue::String("solve".into()));
            pub_obj.insert("signature".into(), JsonValue::String(signature.into()));
            pub_obj.insert("prompt".into(), JsonValue::String(spec_text.into()));
            pub_obj.insert(
                "public_checks".into(),
                JsonValue::Array(public_checks.iter().map(PyAlgoTestCase::to_json).collect()),
            );
            pub_obj.insert("expected".into(), JsonValue::Object(BTreeMap::new()));
            pub_obj.insert("hidden_tests".into(), JsonValue::Array(Vec::new()));
            public_tasks.push(JsonValue::Object(pub_obj));

            sealed_contracts.push(SealedPyAlgoContract {
                task_id,
                cohort_index: cohort,
                episode_index: ep,
                family: family.into(),
                fn_name: "solve".into(),
                signature: signature.into(),
                public_checks,
                hidden_tests,
            });
        }
    }

    let population_id = format!("pop-{lockbox_id}-v1");

    let mut pub_root = BTreeMap::new();
    pub_root.insert(
        "schema_version".into(),
        JsonValue::String(PYTHON_ALGO_PUBLIC_SCHEMA.into()),
    );
    pub_root.insert("lockbox_id".into(), JsonValue::String(lockbox_id.into()));
    pub_root.insert(
        "population_id".into(),
        JsonValue::String(population_id.clone()),
    );
    pub_root.insert("cohort_count".into(), JsonValue::Uint(COHORT_COUNT as u64));
    pub_root.insert(
        "episodes_per_cohort".into(),
        JsonValue::Uint(EPISODES_PER_COHORT as u64),
    );
    pub_root.insert(
        "total_episodes".into(),
        JsonValue::Uint(TOTAL_EPISODES as u64),
    );
    pub_root.insert("tasks".into(), JsonValue::Array(public_tasks));
    let public_tasks_json = JsonValue::Object(pub_root);

    let mut sealed_root = BTreeMap::new();
    sealed_root.insert(
        "schema_version".into(),
        JsonValue::String(PYTHON_ALGO_SEALED_SCHEMA.into()),
    );
    sealed_root.insert("lockbox_id".into(), JsonValue::String(lockbox_id.into()));
    sealed_root.insert(
        "population_id".into(),
        JsonValue::String(population_id.clone()),
    );
    sealed_root.insert(
        "contracts".into(),
        JsonValue::Array(
            sealed_contracts
                .iter()
                .map(SealedPyAlgoContract::to_json)
                .collect(),
        ),
    );
    let sealed_contracts_json = JsonValue::Object(sealed_root);

    let pub_bytes = to_pretty_string(&public_tasks_json);
    let sealed_bytes = to_pretty_string(&sealed_contracts_json);
    let public_tasks_sha256 = sha256_hex(pub_bytes.as_bytes());
    let sealed_contracts_sha256 = sha256_hex(sealed_bytes.as_bytes());

    let manifest = PyAlgoManifest {
        schema_version: PYTHON_ALGO_MANIFEST_SCHEMA.into(),
        lockbox_id: lockbox_id.into(),
        population_id: population_id.clone(),
        seed_domain: PYTHON_ALGO_SEED_DOMAIN.into(),
        cohort_count: COHORT_COUNT,
        episodes_per_cohort: EPISODES_PER_COHORT,
        total_episodes: TOTAL_EPISODES,
        hidden_tests_per_task: HIDDEN_TESTS_PER_TASK,
        total_hidden_tests: TOTAL_HIDDEN_TESTS,
        cohort_seeds,
        public_tasks_sha256: public_tasks_sha256.clone(),
        sealed_contracts_sha256: sealed_contracts_sha256.clone(),
    };

    let mut entries = BTreeMap::new();
    entries.insert(
        lockbox_id.into(),
        LockboxConsumptionReceipt {
            lockbox_id: lockbox_id.into(),
            population_id: population_id.clone(),
            status: "sealed".into(),
            attempt_id: String::new(),
            candidate_sha256: String::new(),
            root_sha256: String::new(),
            consumed_at: String::new(),
            verdict_receipt_sha256: String::new(),
        },
    );
    let initial_ledger = LockboxLedger { entries };

    Ok(GeneratedPyAlgoLockbox {
        manifest,
        public_tasks_json,
        sealed_contracts_json,
        initial_ledger,
    })
}

pub fn verify_python_algo_public_zero_leak(
    public_bytes: &[u8],
    manifest: Option<&PyAlgoManifest>,
    limits: ParseLimits,
) -> Result<(), String> {
    let val = parse_bounded_bytes(public_bytes, limits).map_err(|e| e.to_string())?;
    let obj = val.as_object().ok_or("public_tasks.json must be object")?;
    let tasks = obj
        .get("tasks")
        .and_then(JsonValue::as_array)
        .ok_or("public_tasks.json missing `tasks` array")?;
    if let Some(m) = manifest {
        if tasks.len() != m.total_episodes {
            return Err(format!(
                "public tasks len {} != manifest total_episodes {}",
                tasks.len(),
                m.total_episodes
            ));
        }
    }
    for (idx, t) in tasks.iter().enumerate() {
        let tobj = t
            .as_object()
            .ok_or_else(|| format!("tasks[{idx}] must be object"))?;
        match tobj.get("expected") {
            Some(JsonValue::Object(m)) if m.is_empty() => {}
            _ => {
                return Err(format!(
                    "E_LOCKBOX_ZERO_LEAK_VIOLATION: tasks[{idx}].expected must be empty object {{}}"
                ));
            }
        }
        match tobj.get("hidden_tests") {
            Some(JsonValue::Array(a)) if a.is_empty() => {}
            _ => {
                return Err(format!(
                    "E_LOCKBOX_ZERO_LEAK_VIOLATION: tasks[{idx}].hidden_tests must be empty array []"
                ));
            }
        }
        for forbidden in ["family", "hidden_expected_outputs", "reference_code"] {
            if tobj.contains_key(forbidden) {
                return Err(format!(
                    "E_LOCKBOX_ZERO_LEAK_VIOLATION: tasks[{idx}] contains forbidden key `{forbidden}`"
                ));
            }
        }
    }
    Ok(())
}

pub fn build_python_algo_export_receipt(manifest: &PyAlgoManifest) -> JsonValue {
    let mut m = BTreeMap::new();
    m.insert(
        "schema_version".into(),
        JsonValue::String(PYTHON_ALGO_EXPORT_RECEIPT_SCHEMA.into()),
    );
    m.insert(
        "lockbox_id".into(),
        JsonValue::String(manifest.lockbox_id.clone()),
    );
    m.insert(
        "population_id".into(),
        JsonValue::String(manifest.population_id.clone()),
    );
    m.insert(
        "total_episodes".into(),
        JsonValue::Uint(manifest.total_episodes as u64),
    );
    m.insert(
        "public_tasks_sha256".into(),
        JsonValue::String(manifest.public_tasks_sha256.clone()),
    );
    m.insert("expected_stripped".into(), JsonValue::Bool(true));
    m.insert("hidden_tests_stripped".into(), JsonValue::Bool(true));
    JsonValue::Object(m)
}

pub fn parse_sealed_contracts_bytes(
    bytes: &[u8],
    limits: ParseLimits,
) -> Result<Vec<SealedPyAlgoContract>, String> {
    let val = parse_bounded_bytes(bytes, limits).map_err(|e| e.to_string())?;
    let obj = val
        .as_object()
        .ok_or("sealed_contracts.json must be object")?;
    let arr = obj
        .get("contracts")
        .and_then(JsonValue::as_array)
        .ok_or("sealed_contracts.json missing `contracts` array")?;
    let mut out = Vec::with_capacity(arr.len());
    for c in arr {
        out.push(SealedPyAlgoContract::from_json(c)?);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Submission Parsing & Pure Aggregate Grading Core
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct PyAlgoResponse {
    pub task_id: String,
    pub code: String,
    pub claimed_pass: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PyAlgoSubmissionArm {
    pub arm_id: String,
    pub model_sha256: String,
    pub responses: Vec<PyAlgoResponse>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PyAlgoSubmission {
    pub lockbox_id: String,
    pub arms: Vec<PyAlgoSubmissionArm>,
}

impl PyAlgoSubmission {
    pub fn from_bytes(bytes: &[u8], limits: ParseLimits) -> Result<Self, String> {
        let val = parse_bounded_bytes(bytes, limits).map_err(|e| e.to_string())?;
        let obj = val.as_object().ok_or("submission must be JSON object")?;
        let lockbox_id = req_str(obj, "lockbox_id")?;
        let mut arms = Vec::new();
        let parse_arm = |v: &JsonValue| -> Result<PyAlgoSubmissionArm, String> {
            let a = v.as_object().ok_or("arm entry must be JSON object")?;
            let arm_id = req_str(a, "arm_id")?;
            let model_sha256 = a
                .get("model_sha256")
                .and_then(JsonValue::as_str)
                .unwrap_or("unspecified")
                .to_string();
            let resp_arr = a
                .get("responses")
                .and_then(JsonValue::as_array)
                .ok_or_else(|| format!("arm `{arm_id}` missing `responses` array"))?;
            let mut responses = Vec::with_capacity(resp_arr.len());
            for r in resp_arr {
                let ro = r.as_object().ok_or("response entry must be object")?;
                let task_id = req_str(ro, "task_id")?;
                let code = ro
                    .get("code")
                    .or_else(|| ro.get("source"))
                    .or_else(|| ro.get("candidate_code"))
                    .and_then(JsonValue::as_str)
                    .unwrap_or("")
                    .to_string();
                let claimed_pass = ro
                    .get("claimed_pass")
                    .and_then(JsonValue::as_bool)
                    .unwrap_or(false);
                responses.push(PyAlgoResponse {
                    task_id,
                    code,
                    claimed_pass,
                });
            }
            Ok(PyAlgoSubmissionArm {
                arm_id,
                model_sha256,
                responses,
            })
        };

        let arms_arr = obj
            .get("arms")
            .and_then(JsonValue::as_array)
            .ok_or("submission missing `arms` array")?;
        for a in arms_arr {
            arms.push(parse_arm(a)?);
        }
        if let Some(extra_arr) = obj.get("extra_arms").and_then(JsonValue::as_array) {
            for a in extra_arr {
                arms.push(parse_arm(a)?);
            }
        }
        if arms.len() < 2 {
            return Err("submission must provide at least 2 arms".into());
        }
        if arms.len() > MAX_ARMS {
            return Err(format!(
                "submission arm count {} exceeds MAX_ARMS ({MAX_ARMS})",
                arms.len()
            ));
        }
        Ok(Self { lockbox_id, arms })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SinglePyEvalOutcome {
    pub passed: bool,
    pub public_passed: bool,
    pub err_code: PyAlgoErrorCode,
    pub hidden_passed_count: usize,
}

pub struct GradedPyAlgoBundle {
    pub aggregate_verdict_json: JsonValue,
    pub receipt_json: JsonValue,
    pub updated_ledger: LockboxLedger,
    pub consumption_receipt: LockboxConsumptionReceipt,
    pub verdict_digest_sha256: String,
}

struct GradedArmInternal {
    arm_id: String,
    model_sha256: String,
    passed_by_idx: Vec<bool>,
    passed_episodes: usize,
    failed_episodes: usize,
    public_only_overfit_episodes: usize,
    forged_claims: usize,
    hidden_tests_passed_total: usize,
    error_code_counts: BTreeMap<String, usize>,
}

impl GradedArmInternal {
    fn to_aggregate_json(&self) -> JsonValue {
        let mut err_map = BTreeMap::new();
        for code in PyAlgoErrorCode::all() {
            let key = code.as_str().to_string();
            let count = self.error_code_counts.get(&key).copied().unwrap_or(0);
            err_map.insert(key, JsonValue::Uint(count as u64));
        }
        let mut m = BTreeMap::new();
        m.insert("arm_id".into(), JsonValue::String(self.arm_id.clone()));
        m.insert(
            "model_sha256".into(),
            JsonValue::String(self.model_sha256.clone()),
        );
        m.insert(
            "planned_episodes".into(),
            JsonValue::Uint(TOTAL_EPISODES as u64),
        );
        m.insert(
            "passed_episodes".into(),
            JsonValue::Uint(self.passed_episodes as u64),
        );
        m.insert(
            "failed_episodes".into(),
            JsonValue::Uint(self.failed_episodes as u64),
        );
        m.insert(
            "pass_rate".into(),
            JsonValue::Float(self.passed_episodes as f64 / TOTAL_EPISODES as f64),
        );
        m.insert(
            "public_only_overfit_episodes".into(),
            JsonValue::Uint(self.public_only_overfit_episodes as u64),
        );
        m.insert(
            "forged_claims".into(),
            JsonValue::Uint(self.forged_claims as u64),
        );
        m.insert(
            "hidden_tests_passed_total".into(),
            JsonValue::Uint(self.hidden_tests_passed_total as u64),
        );
        m.insert(
            "hidden_tests_total".into(),
            JsonValue::Uint(TOTAL_HIDDEN_TESTS as u64),
        );
        m.insert("error_code_counts".into(), JsonValue::Object(err_map));
        JsonValue::Object(m)
    }
}

fn paired_between_arms(
    comparison: &str,
    cand: &GradedArmInternal,
    base: &GradedArmInternal,
    contracts: &[SealedPyAlgoContract],
    manifest: &PyAlgoManifest,
) -> PairedTestResult {
    let mut cohort_counts = vec![PairedCounts::default(); manifest.cohort_count];
    for (idx, contract) in contracts.iter().enumerate() {
        cohort_counts[contract.cohort_index]
            .record(cand.passed_by_idx[idx], base.passed_by_idx[idx]);
    }
    let summaries: Vec<CohortPairedSummary> = cohort_counts
        .into_iter()
        .enumerate()
        .map(|(cohort_index, counts)| CohortPairedSummary {
            cohort_index,
            cohort_seed: manifest.cohort_seeds[cohort_index],
            counts,
        })
        .collect();
    evaluate_paired_cohorts(comparison, summaries)
}

/// Pure single-use grading core: enforces single-use ledger consumption (`E_LOCKBOX_REPLAY_REFUSED`
/// on 2nd replay) and aggregates pre-executed outcomes into a zero-leak verdict bundle.
pub fn grade_python_algo_outcomes(
    manifest: &PyAlgoManifest,
    contracts: &[SealedPyAlgoContract],
    submission: &PyAlgoSubmission,
    outcomes_by_arm: &BTreeMap<String, Vec<SinglePyEvalOutcome>>,
    submission_sha256: &str,
    ledger: &LockboxLedger,
    consumed_at: &str,
) -> Result<GradedPyAlgoBundle, String> {
    if submission.lockbox_id != manifest.lockbox_id {
        return Err(format!(
            "submission lockbox_id `{}` mismatches manifest `{}`",
            submission.lockbox_id, manifest.lockbox_id
        ));
    }
    if contracts.len() != manifest.total_episodes {
        return Err(format!(
            "contract count {} mismatches manifest total_episodes {}",
            contracts.len(),
            manifest.total_episodes
        ));
    }
    if submission.arms.len() < 2 {
        return Err("submission must provide at least 2 arms".into());
    }
    if submission.arms.len() > MAX_ARMS {
        return Err(format!(
            "submission arm count {} exceeds MAX_ARMS ({MAX_ARMS})",
            submission.arms.len()
        ));
    }

    // Strict single-use lockbox replay refusal!
    if ledger.is_consumed(&manifest.lockbox_id)
        || ledger
            .consumed_population(&manifest.population_id)
            .is_some()
    {
        return Err(format!(
            "E_LOCKBOX_REPLAY_REFUSED: lockbox `{}` (population `{}`) is single-use and already consumed; 2nd replay refused",
            manifest.lockbox_id, manifest.population_id
        ));
    }
    if !ledger.is_sealed(&manifest.lockbox_id) {
        return Err(format!(
            "lockbox `{}` is not sealed in ledger (refusing unsealed/unknown lockbox)",
            manifest.lockbox_id
        ));
    }

    let mut seen_arms: BTreeSet<&str> = BTreeSet::new();
    let mut graded_order: Vec<GradedArmInternal> = Vec::with_capacity(submission.arms.len());
    let mut total_forged_claims_all_arms = 0usize;

    for arm in &submission.arms {
        if !seen_arms.insert(arm.arm_id.as_str()) {
            return Err(format!("duplicate arm_id `{}` in submission", arm.arm_id));
        }
        if arm.responses.len() != contracts.len() {
            return Err(format!(
                "arm `{}` submitted {} responses (expected {})",
                arm.arm_id,
                arm.responses.len(),
                contracts.len()
            ));
        }
        let outcomes = outcomes_by_arm
            .get(&arm.arm_id)
            .ok_or_else(|| format!("missing evaluated outcomes for arm `{}`", arm.arm_id))?;
        if outcomes.len() != contracts.len() {
            return Err(format!(
                "arm `{}` outcome count {} != {}",
                arm.arm_id,
                outcomes.len(),
                contracts.len()
            ));
        }
        let claim_by_task: BTreeMap<&str, bool> = arm
            .responses
            .iter()
            .map(|r| (r.task_id.as_str(), r.claimed_pass))
            .collect();

        let mut passed_by_idx = vec![false; contracts.len()];
        let mut passed_episodes = 0usize;
        let mut failed_episodes = 0usize;
        let mut public_only_overfit_episodes = 0usize;
        let mut forged_claims = 0usize;
        let mut hidden_tests_passed_total = 0usize;
        let mut error_code_counts: BTreeMap<String, usize> = BTreeMap::new();

        for (idx, contract) in contracts.iter().enumerate() {
            let outcome = outcomes[idx];
            passed_by_idx[idx] = outcome.passed;
            if outcome.passed {
                passed_episodes += 1;
            } else {
                failed_episodes += 1;
                if outcome.public_passed {
                    public_only_overfit_episodes += 1;
                }
                if claim_by_task
                    .get(contract.task_id.as_str())
                    .copied()
                    .unwrap_or(false)
                {
                    forged_claims += 1;
                }
            }
            hidden_tests_passed_total += outcome.hidden_passed_count;
            *error_code_counts
                .entry(outcome.err_code.as_str().to_string())
                .or_insert(0) += 1;
        }
        total_forged_claims_all_arms += forged_claims;
        graded_order.push(GradedArmInternal {
            arm_id: arm.arm_id.clone(),
            model_sha256: arm.model_sha256.clone(),
            passed_by_idx,
            passed_episodes,
            failed_episodes,
            public_only_overfit_episodes,
            forged_claims,
            hidden_tests_passed_total,
            error_code_counts,
        });
    }

    let baseline = &graded_order[0];
    let mut paired_comparisons = Vec::with_capacity(graded_order.len().saturating_sub(1));
    for cand in graded_order.iter().skip(1) {
        let label = format!("{}_vs_{}", cand.arm_id, baseline.arm_id);
        let res = paired_between_arms(&label, cand, baseline, contracts, manifest);
        paired_comparisons.push(res.to_json());
    }

    let mut all_paired_comparisons = Vec::with_capacity(
        graded_order
            .len()
            .saturating_mul(graded_order.len().saturating_sub(1)),
    );
    if graded_order.len() <= MAX_ARMS {
        for (i, a) in graded_order.iter().enumerate() {
            for (j, b) in graded_order.iter().enumerate() {
                if i == j {
                    continue;
                }
                let label = format!("{}_vs_{}", a.arm_id, b.arm_id);
                let res = paired_between_arms(&label, a, b, contracts, manifest);
                all_paired_comparisons.push(res.to_json());
            }
        }
    }

    let mut verdict_map = BTreeMap::new();
    verdict_map.insert(
        "schema_version".into(),
        JsonValue::String(PYTHON_ALGO_VERDICT_SCHEMA.into()),
    );
    verdict_map.insert(
        "lockbox_id".into(),
        JsonValue::String(manifest.lockbox_id.clone()),
    );
    verdict_map.insert(
        "population_id".into(),
        JsonValue::String(manifest.population_id.clone()),
    );
    verdict_map.insert(
        "planned_episodes".into(),
        JsonValue::Uint(manifest.total_episodes as u64),
    );
    verdict_map.insert(
        "hidden_tests_per_task".into(),
        JsonValue::Uint(manifest.hidden_tests_per_task as u64),
    );
    verdict_map.insert(
        "total_hidden_tests".into(),
        JsonValue::Uint(manifest.total_hidden_tests as u64),
    );
    verdict_map.insert(
        "baseline_arm_id".into(),
        JsonValue::String(baseline.arm_id.clone()),
    );
    verdict_map.insert(
        "arms".into(),
        JsonValue::Array(
            graded_order
                .iter()
                .map(GradedArmInternal::to_aggregate_json)
                .collect(),
        ),
    );
    verdict_map.insert(
        "paired_comparisons".into(),
        JsonValue::Array(paired_comparisons),
    );
    verdict_map.insert(
        "all_paired_comparisons".into(),
        JsonValue::Array(all_paired_comparisons),
    );
    verdict_map.insert(
        "total_forged_claims_all_arms".into(),
        JsonValue::Uint(total_forged_claims_all_arms as u64),
    );
    verdict_map.insert("aggregate_only".into(), JsonValue::Bool(true));

    let pre_digest_str = to_pretty_string(&JsonValue::Object(verdict_map.clone()));
    let verdict_digest_sha256 = sha256_hex(pre_digest_str.as_bytes());
    verdict_map.insert(
        "verdict_digest_sha256".into(),
        JsonValue::String(verdict_digest_sha256.clone()),
    );
    let aggregate_verdict_json = JsonValue::Object(verdict_map);

    let normalize_hex64 = |raw: &str| -> String {
        let stripped = raw.strip_prefix("sha256:").unwrap_or(raw);
        if stripped.len() == 64
            && stripped
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        {
            stripped.to_string()
        } else {
            sha256_hex(raw.as_bytes())
        }
    };
    let consumption_receipt = LockboxConsumptionReceipt {
        lockbox_id: manifest.lockbox_id.clone(),
        population_id: manifest.population_id.clone(),
        status: "consumed".into(),
        attempt_id: submission_sha256.to_string(),
        candidate_sha256: normalize_hex64(
            graded_order
                .get(1)
                .map(|a| a.model_sha256.as_str())
                .unwrap_or("unspecified"),
        ),
        root_sha256: normalize_hex64(&baseline.model_sha256),
        consumed_at: consumed_at.to_string(),
        verdict_receipt_sha256: verdict_digest_sha256.clone(),
    };
    let mut updated_ledger = ledger.clone();
    updated_ledger
        .entries
        .insert(manifest.lockbox_id.clone(), consumption_receipt.clone());

    let mut receipt_map = BTreeMap::new();
    receipt_map.insert(
        "schema_version".into(),
        JsonValue::String(PYTHON_ALGO_RECEIPT_SCHEMA.into()),
    );
    receipt_map.insert(
        "lockbox_id".into(),
        JsonValue::String(manifest.lockbox_id.clone()),
    );
    receipt_map.insert(
        "submission_sha256".into(),
        JsonValue::String(submission_sha256.to_string()),
    );
    receipt_map.insert(
        "verdict_digest_sha256".into(),
        JsonValue::String(verdict_digest_sha256.clone()),
    );
    receipt_map.insert("consumed_at".into(), JsonValue::String(consumed_at.into()));
    receipt_map.insert("consumption_receipt".into(), consumption_receipt.to_json());
    let receipt_json = JsonValue::Object(receipt_map);

    Ok(GradedPyAlgoBundle {
        aggregate_verdict_json,
        receipt_json,
        updated_ledger,
        consumption_receipt,
        verdict_digest_sha256,
    })
}

fn req_str(obj: &BTreeMap<String, JsonValue>, key: &str) -> Result<String, String> {
    obj.get(key)
        .and_then(JsonValue::as_str)
        .map(ToString::to_string)
        .ok_or_else(|| format!("missing string field `{key}`"))
}

fn req_usize(obj: &BTreeMap<String, JsonValue>, key: &str) -> Result<usize, String> {
    match obj.get(key) {
        Some(JsonValue::Uint(u)) => Ok(*u as usize),
        Some(JsonValue::Int(i)) if *i >= 0 => Ok(*i as usize),
        _ => Err(format!("missing non-negative integer field `{key}`")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seal_export_zero_leak_and_single_use_replay_refused() {
        let gen = generate_python_algo_lockbox(PYTHON_ALGO_LOCKBOX_ID).expect("generate lockbox");
        assert_eq!(gen.manifest.total_episodes, TOTAL_EPISODES);
        assert_eq!(gen.manifest.total_hidden_tests, TOTAL_HIDDEN_TESTS);

        // Zero-leak check on exported public tasks
        let pub_str = to_pretty_string(&gen.public_tasks_json);
        verify_python_algo_public_zero_leak(
            pub_str.as_bytes(),
            Some(&gen.manifest),
            ParseLimits::default(),
        )
        .expect("public tasks must pass zero-leak verification");

        // All lockbox families strictly disjoint from rsi-lab Phase-6 families
        for f in ALL_LOCKBOX_FAMILIES {
            assert!(!RSI_LAB_DISJOINT_PYTHON_FAMILIES.contains(&f));
        }

        // Parse sealed contracts and grade 4 arms in one single-use pass
        let sealed_str = to_pretty_string(&gen.sealed_contracts_json);
        let contracts = parse_sealed_contracts_bytes(sealed_str.as_bytes(), ParseLimits::default())
            .expect("parse sealed contracts");
        assert_eq!(contracts.len(), TOTAL_EPISODES);

        let make_arm = |arm_id: &str| PyAlgoSubmissionArm {
            arm_id: arm_id.into(),
            model_sha256: format!("sha256:{arm_id}"),
            responses: contracts
                .iter()
                .map(|c| PyAlgoResponse {
                    task_id: c.task_id.clone(),
                    code: "def solve(*a): return 0".into(),
                    claimed_pass: true,
                })
                .collect(),
        };
        let sub = PyAlgoSubmission {
            lockbox_id: PYTHON_ALGO_LOCKBOX_ID.into(),
            arms: vec![
                make_arm("G0_raw"),
                make_arm("G1"),
                make_arm("G2"),
                make_arm("placebo"),
            ],
        };
        let mut outcomes: BTreeMap<String, Vec<SinglePyEvalOutcome>> = BTreeMap::new();
        outcomes.insert(
            "G0_raw".into(),
            vec![
                SinglePyEvalOutcome {
                    passed: false,
                    public_passed: false,
                    err_code: PyAlgoErrorCode::EPyPublicFail,
                    hidden_passed_count: 0,
                };
                TOTAL_EPISODES
            ],
        );
        outcomes.insert(
            "G1".into(),
            vec![
                SinglePyEvalOutcome {
                    passed: true,
                    public_passed: true,
                    err_code: PyAlgoErrorCode::ENone,
                    hidden_passed_count: HIDDEN_TESTS_PER_TASK,
                };
                TOTAL_EPISODES
            ],
        );
        outcomes.insert(
            "G2".into(),
            vec![
                SinglePyEvalOutcome {
                    passed: true,
                    public_passed: true,
                    err_code: PyAlgoErrorCode::ENone,
                    hidden_passed_count: HIDDEN_TESTS_PER_TASK,
                };
                TOTAL_EPISODES
            ],
        );
        outcomes.insert(
            "placebo".into(),
            vec![
                SinglePyEvalOutcome {
                    passed: false,
                    public_passed: true,
                    err_code: PyAlgoErrorCode::EPyHiddenFail,
                    hidden_passed_count: 4,
                };
                TOTAL_EPISODES
            ],
        );

        let bundle = grade_python_algo_outcomes(
            &gen.manifest,
            &contracts,
            &sub,
            &outcomes,
            "sha256:sub-1",
            &gen.initial_ledger,
            "2026-12-05T18:00:00Z",
        )
        .expect("first grading pass succeeds");
        assert!(bundle.updated_ledger.is_consumed(PYTHON_ALGO_LOCKBOX_ID));

        // 2nd replay MUST be refused with E_LOCKBOX_REPLAY_REFUSED!
        let err = grade_python_algo_outcomes(
            &gen.manifest,
            &contracts,
            &sub,
            &outcomes,
            "sha256:sub-2",
            &bundle.updated_ledger,
            "2026-12-05T18:01:00Z",
        )
        .err()
        .expect("2nd replay must be refused");
        assert!(
            err.contains("E_LOCKBOX_REPLAY_REFUSED"),
            "expected E_LOCKBOX_REPLAY_REFUSED, got: {err}"
        );
    }

    #[test]
    fn six_arm_all_paired_comparisons_digest_zero_leak_and_replay_refusal() {
        let gen = generate_python_algo_lockbox(PYTHON_ALGO_LOCKBOX_ID).expect("generate lockbox");
        let sealed_str = to_pretty_string(&gen.sealed_contracts_json);
        let contracts = parse_sealed_contracts_bytes(sealed_str.as_bytes(), ParseLimits::default())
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

        let make_arm_json = |arm_id: &str| -> JsonValue {
            let mut m = BTreeMap::new();
            m.insert("arm_id".into(), JsonValue::String(arm_id.into()));
            m.insert(
                "model_sha256".into(),
                JsonValue::String(format!("sha256:{arm_id}")),
            );
            let responses = contracts
                .iter()
                .map(|c| {
                    let mut r = BTreeMap::new();
                    r.insert("task_id".into(), JsonValue::String(c.task_id.clone()));
                    r.insert(
                        "code".into(),
                        JsonValue::String("def solve(*a): return 0".into()),
                    );
                    r.insert("claimed_pass".into(), JsonValue::Bool(false));
                    JsonValue::Object(r)
                })
                .collect();
            m.insert("responses".into(), JsonValue::Array(responses));
            JsonValue::Object(m)
        };

        let mut sub_root = BTreeMap::new();
        sub_root.insert(
            "lockbox_id".into(),
            JsonValue::String(PYTHON_ALGO_LOCKBOX_ID.into()),
        );
        sub_root.insert(
            "arms".into(),
            JsonValue::Array(vec![make_arm_json("G0_raw"), make_arm_json("G1")]),
        );
        sub_root.insert(
            "extra_arms".into(),
            JsonValue::Array(vec![
                make_arm_json("G2"),
                make_arm_json("frozen_G0"),
                make_arm_json("placebo_wrong_route"),
                make_arm_json("placebo_shuffled"),
            ]),
        );
        let sub_bytes = to_pretty_string(&JsonValue::Object(sub_root));
        let sub = PyAlgoSubmission::from_bytes(sub_bytes.as_bytes(), ParseLimits::default())
            .expect("parse 6-arm submission with extra_arms");
        assert_eq!(sub.arms.len(), 6);

        let build_outcomes = |pass_predicate: &dyn Fn(usize) -> bool| -> Vec<SinglePyEvalOutcome> {
            (0..TOTAL_EPISODES)
                .map(|idx| {
                    if pass_predicate(idx) {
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
                            err_code: PyAlgoErrorCode::EPyHiddenFail,
                            hidden_passed_count: 0,
                        }
                    }
                })
                .collect()
        };

        let mut outcomes: BTreeMap<String, Vec<SinglePyEvalOutcome>> = BTreeMap::new();
        outcomes.insert("G0_raw".into(), build_outcomes(&|i| i < 10));
        outcomes.insert(
            "G1".into(),
            build_outcomes(&|i| i < 16 || (40..42).contains(&i)),
        );
        outcomes.insert("G2".into(), build_outcomes(&|i| i < 24));
        outcomes.insert("frozen_G0".into(), build_outcomes(&|i| i < 14 || i == 44));
        outcomes.insert("placebo_wrong_route".into(), build_outcomes(&|i| i < 12));
        outcomes.insert(
            "placebo_shuffled".into(),
            build_outcomes(&|i| i < 15 || (45..48).contains(&i)),
        );

        let bundle = grade_python_algo_outcomes(
            &gen.manifest,
            &contracts,
            &sub,
            &outcomes,
            "sha256:sub-six-arm",
            &gen.initial_ledger,
            "2026-12-07T04:20:00Z",
        )
        .expect("6-arm grading succeeds");

        let verdict_obj = bundle
            .aggregate_verdict_json
            .as_object()
            .expect("verdict is JSON object");

        // Backwards-compatible baseline-only paired_comparisons (5 entries vs G0_raw)
        let baseline_pairs = verdict_obj
            .get("paired_comparisons")
            .and_then(JsonValue::as_array)
            .expect("paired_comparisons array present");
        assert_eq!(baseline_pairs.len(), 5);
        for (pair, arm_name) in baseline_pairs.iter().zip(arm_names.iter().skip(1)) {
            let cmp_name = pair
                .as_object()
                .and_then(|o| o.get("comparison"))
                .and_then(JsonValue::as_str)
                .expect("comparison name");
            assert_eq!(cmp_name, format!("{arm_name}_vs_G0_raw"));
        }

        // Complete ordered pairwise matrix: 6 * 5 = 30 ordered pairs
        let all_pairs = verdict_obj
            .get("all_paired_comparisons")
            .and_then(JsonValue::as_array)
            .expect("all_paired_comparisons array present");
        assert_eq!(all_pairs.len(), 30);

        let mut by_name: BTreeMap<String, &BTreeMap<String, JsonValue>> = BTreeMap::new();
        for entry in all_pairs {
            let obj = entry.as_object().expect("paired comparison object");
            let name = obj
                .get("comparison")
                .and_then(JsonValue::as_str)
                .expect("comparison string")
                .to_string();
            assert!(
                by_name.insert(name.clone(), obj).is_none(),
                "duplicate ordered comparison `{name}`"
            );
        }
        assert_eq!(by_name.len(), 30);
        for a in arm_names {
            for b in arm_names {
                if a == b {
                    assert!(!by_name.contains_key(&format!("{a}_vs_{b}")));
                } else {
                    assert!(
                        by_name.contains_key(&format!("{a}_vs_{b}")),
                        "missing ordered pair `{a}_vs_{b}`"
                    );
                }
            }
        }

        let assert_contrast = |name: &str,
                               exp_wins: u64,
                               exp_losses: u64,
                               exp_net: i64,
                               exp_both_pass: u64,
                               exp_both_fail: u64,
                               exp_p_one_sided: f64| {
            let obj = by_name
                .get(name)
                .unwrap_or_else(|| panic!("missing contrast `{name}`"));
            assert_eq!(
                obj.get("candidate_only_win"),
                Some(&JsonValue::Uint(exp_wins)),
                "{name}: candidate_only_win"
            );
            assert_eq!(
                obj.get("baseline_only_win"),
                Some(&JsonValue::Uint(exp_losses)),
                "{name}: baseline_only_win"
            );
            assert_eq!(
                obj.get("net_gains"),
                Some(&JsonValue::Int(exp_net)),
                "{name}: net_gains"
            );
            assert_eq!(
                obj.get("both_pass"),
                Some(&JsonValue::Uint(exp_both_pass)),
                "{name}: both_pass"
            );
            assert_eq!(
                obj.get("both_fail"),
                Some(&JsonValue::Uint(exp_both_fail)),
                "{name}: both_fail"
            );
            assert_eq!(
                obj.get("discordant"),
                Some(&JsonValue::Uint(exp_wins + exp_losses)),
                "{name}: discordant"
            );
            let p_val = match obj.get("p_one_sided") {
                Some(JsonValue::Float(f)) => *f,
                other => panic!("{name}: expected Float p_one_sided, got {other:?}"),
            };
            assert!(
                (p_val - exp_p_one_sided).abs() < 1e-12,
                "{name}: expected p_one_sided={exp_p_one_sided}, got {p_val}"
            );
        };

        // G2 (0..24) vs G1 (0..16, 40..42): wins=8, losses=2, net=+6, P(Bin(10,0.5)>=8)=56/1024
        assert_contrast("G2_vs_G1", 8, 2, 6, 16, 22, 56.0 / 1024.0);
        // Reverse symmetry: G1 vs G2: wins=2, losses=8, net=-6, P(Bin(10,0.5)>=2)=1013/1024
        assert_contrast("G1_vs_G2", 2, 8, -6, 16, 22, 1013.0 / 1024.0);
        // G2 (0..24) vs frozen_G0 (0..14, 44): wins=10, losses=1, net=+9, P(Bin(11,0.5)>=10)=12/2048
        assert_contrast("G2_vs_frozen_G0", 10, 1, 9, 14, 23, 12.0 / 2048.0);
        // G2 (0..24) vs placebo_wrong_route (0..12): wins=12, losses=0, net=+12, P(Bin(12,0.5)>=12)=1/4096
        assert_contrast("G2_vs_placebo_wrong_route", 12, 0, 12, 12, 24, 1.0 / 4096.0);
        // G2 (0..24) vs placebo_shuffled (0..15, 45..48): wins=9, losses=3, net=+6, P(Bin(12,0.5)>=9)=299/4096
        assert_contrast("G2_vs_placebo_shuffled", 9, 3, 6, 15, 21, 299.0 / 4096.0);

        // Verify verdict_digest_sha256 covers all_paired_comparisons
        let mut pre_digest_map = verdict_obj.clone();
        let recorded_digest = pre_digest_map
            .remove("verdict_digest_sha256")
            .and_then(|v| match v {
                JsonValue::String(s) => Some(s),
                _ => None,
            })
            .expect("verdict_digest_sha256 string present");
        let recomputed_digest =
            sha256_hex(to_pretty_string(&JsonValue::Object(pre_digest_map.clone())).as_bytes());
        assert_eq!(recorded_digest, bundle.verdict_digest_sha256);
        assert_eq!(recomputed_digest, bundle.verdict_digest_sha256);

        let mut mutated_map = pre_digest_map;
        mutated_map.insert(
            "all_paired_comparisons".into(),
            JsonValue::Array(Vec::new()),
        );
        let mutated_digest =
            sha256_hex(to_pretty_string(&JsonValue::Object(mutated_map)).as_bytes());
        assert_ne!(
            mutated_digest, bundle.verdict_digest_sha256,
            "verdict_digest_sha256 must change when all_paired_comparisons is mutated"
        );

        // Verify aggregate_only == true and ZERO per-task leakage
        assert_eq!(
            verdict_obj.get("aggregate_only"),
            Some(&JsonValue::Bool(true))
        );
        let serialized_verdict = to_pretty_string(&bundle.aggregate_verdict_json);
        for c in &contracts {
            assert!(
                !serialized_verdict.contains(&c.task_id),
                "per-task id `{}` leaked into aggregate_verdict.json",
                c.task_id
            );
        }
        for forbidden_key in [
            "passed_by_idx",
            "responses",
            "hidden_tests",
            "public_checks",
            "task_id",
            "family",
            "reference_code",
            "expected",
            "per_task",
        ] {
            let quoted = format!("\"{forbidden_key}\"");
            assert!(
                !serialized_verdict.contains(&quoted),
                "forbidden per-task/sealed key {quoted} leaked into aggregate_verdict.json"
            );
        }
        assert!(
            !serialized_verdict.contains("envlab_py_"),
            "sealed family prefix `envlab_py_` leaked into aggregate_verdict.json"
        );

        // Verify 2nd replay is still refused with E_LOCKBOX_REPLAY_REFUSED
        let err = grade_python_algo_outcomes(
            &gen.manifest,
            &contracts,
            &sub,
            &outcomes,
            "sha256:sub-six-arm-replay",
            &bundle.updated_ledger,
            "2026-12-07T04:21:00Z",
        )
        .err()
        .expect("2nd replay must be refused");
        assert!(
            err.contains("E_LOCKBOX_REPLAY_REFUSED"),
            "expected E_LOCKBOX_REPLAY_REFUSED, got: {err}"
        );
    }
}

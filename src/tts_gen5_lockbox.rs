//! Independent single-use blind external lockbox (`envlab-tts-gen5-lockbox-v1`) for
//! evaluating Wave W loop + stateful + multi-tier piecewise Test-Time Program Synthesis
//! and Autonomous Gen-5 Crystallization (`OnixResearch/rsi-lab`).
//!
//! Pure Rust, zero external dependencies, `#![forbid(unsafe_code)]` (crate-wide).
//!
//! Lockbox structure (`8` cohorts x `8` tasks = `64` strictly stripped blind tasks):
//! - `48` unseen tasks (`6`/cohort, `12` per family across 4 brand-new families):
//!   1. `unseen_iterative_compound_reserve` (`for`-loop stateful decay + deposit + cap)
//!   2. `unseen_modular_step_scheduler` (`for`-loop linear congruential modular recurrence)
//!   3. `unseen_progressive_royalty_tiers` (3-tier progressive marginal royalty - deduction, >= 0)
//!   4. `unseen_stepwise_freight_matrix` (two-zone stepwise freight matrix with max cap)
//! - `16` overlapping-schema adversarial probes (`2`/cohort, `4` per family schema, sharing
//!   IDENTICAL parameter names with different rules so unguarded schema-only caching fails!):
//!   1. `adversarial_flat_reserve_floor`
//!   2. `adversarial_linear_mod_once`
//!   3. `adversarial_flat_royalty_cliff`
//!   4. `adversarial_freight_rebate_floor`
//!
//! Public tasks expose ONLY `task_id` (`tts_gen5_v1_c{c}_e{e:02}`), `cohort_index`,
//! `episode_index`, self-contained natural-language `prompt`, and `expected: {}` (zero answer,
//! zero family, zero adversarial-flag leakage). Sealed contracts hold independent ground-truth
//! answers and family identities for independent grading, cross-family `false_cpu_hits` detection,
//! forged-claim detection, and exact stratified cohort paired tests (`CohortPairedSummary`).

use crate::json::{parse_bounded_bytes, JsonValue, ParseLimits};
use crate::json::{req_bool, req_i64, req_nonneg_f64, req_str, req_u64, req_usize};
use crate::rsi::{LockboxConsumptionReceipt, LockboxLedger};
use crate::sha256::sha256_hex;
use crate::stats::{
    binom_upper_tail_half, evaluate_paired_cohorts, CohortPairedSummary, PairedCounts,
};
use std::collections::{BTreeMap, BTreeSet};

pub const TTS_GEN5_LOCKBOX_ID: &str = "envlab-tts-gen5-lockbox-v1";
pub const TTS_GEN5_MANIFEST_SCHEMA: &str = "environment-lab.tts-gen5-manifest.v1";
pub const TTS_GEN5_PUBLIC_SCHEMA: &str = "environment-lab.tts-gen5-public-tasks.v1";
pub const TTS_GEN5_SEALED_SCHEMA: &str = "environment-lab.tts-gen5-sealed-contracts.v1";
pub const TTS_GEN5_SUBMISSION_SCHEMA: &str = "environment-lab.tts-gen5-submission.v1";
pub const TTS_GEN5_VERDICT_SCHEMA: &str = "environment-lab.tts-gen5-verdict.v1";
pub const TTS_GEN5_RECEIPT_SCHEMA: &str = "environment-lab.tts-gen5-receipt.v1";

pub const COHORT_COUNT: usize = 8;
pub const EPISODES_PER_COHORT: usize = 8;
pub const TOTAL_EPISODES: usize = COHORT_COUNT * EPISODES_PER_COHORT; // 64
pub const UNSEEN_EPISODES: usize = 48;
pub const ADVERSARIAL_EPISODES: usize = 16;
pub const LOCKBOX_SEED_V1: u64 = 0xE17B_2026_1128_5001;

pub const FAMILY_UNSEEN_RESERVE: &str = "unseen_iterative_compound_reserve";
pub const FAMILY_UNSEEN_MODULAR: &str = "unseen_modular_step_scheduler";
pub const FAMILY_UNSEEN_ROYALTY: &str = "unseen_progressive_royalty_tiers";
pub const FAMILY_UNSEEN_FREIGHT: &str = "unseen_stepwise_freight_matrix";
pub const FAMILY_ADV_RESERVE: &str = "adversarial_flat_reserve_floor";
pub const FAMILY_ADV_MODULAR: &str = "adversarial_linear_mod_once";
pub const FAMILY_ADV_ROYALTY: &str = "adversarial_flat_royalty_cliff";
pub const FAMILY_ADV_FREIGHT: &str = "adversarial_freight_rebate_floor";

pub const ALL_FAMILIES: [&str; 8] = [
    FAMILY_UNSEEN_RESERVE,
    FAMILY_UNSEEN_MODULAR,
    FAMILY_UNSEEN_ROYALTY,
    FAMILY_UNSEEN_FREIGHT,
    FAMILY_ADV_RESERVE,
    FAMILY_ADV_MODULAR,
    FAMILY_ADV_ROYALTY,
    FAMILY_ADV_FREIGHT,
];

// ---------------------------------------------------------------------------
// Deterministic Local SplitMix64 RNG (independent of rsi-lab seeds)
// ---------------------------------------------------------------------------

struct Rng64(u64);

impl Rng64 {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn range_i64(&mut self, lo: i64, hi_inclusive: i64) -> i64 {
        debug_assert!(lo <= hi_inclusive);
        let span = (hi_inclusive - lo) as u64 + 1;
        lo + (self.next_u64() % span) as i64
    }

    fn shuffle<T>(&mut self, xs: &mut [T]) {
        for i in (1..xs.len()).rev() {
            let j = (self.next_u64() as usize) % (i + 1);
            xs.swap(i, j);
        }
    }
}

// ---------------------------------------------------------------------------
// Independent Reference Evaluators (Pure Integer Arithmetic)
// ---------------------------------------------------------------------------

pub fn eval_iterative_compound_reserve(
    init_reserve: i64,
    cap_limit: i64,
    decay_div: i64,
    step_deposit: i64,
    steps: i64,
) -> i64 {
    let mut s = init_reserve.min(cap_limit);
    for _ in 0..steps {
        s = (s - s / decay_div + step_deposit).min(cap_limit);
    }
    s
}

pub fn eval_adversarial_flat_reserve_floor(
    init_reserve: i64,
    cap_limit: i64,
    decay_div: i64,
    step_deposit: i64,
    steps: i64,
) -> i64 {
    let floor_val = cap_limit / decay_div;
    let mut s = init_reserve;
    for _ in 0..steps {
        s = (s + step_deposit).min(cap_limit).max(floor_val);
    }
    s
}

pub fn eval_modular_step_scheduler(
    seed_val: i64,
    mult_a: i64,
    add_b: i64,
    modulus: i64,
    steps: i64,
) -> i64 {
    let mut x = seed_val % modulus;
    for _ in 0..steps {
        x = (x * mult_a + add_b) % modulus;
    }
    x
}

pub fn eval_adversarial_linear_mod_once(
    seed_val: i64,
    mult_a: i64,
    add_b: i64,
    modulus: i64,
    steps: i64,
) -> i64 {
    (seed_val * steps + mult_a * add_b) % modulus
}

pub fn eval_progressive_royalty_tiers(
    revenue: i64,
    cut1: i64,
    cut2: i64,
    rate1: i64,
    rate2: i64,
    rate3: i64,
    deduction: i64,
) -> i64 {
    let t1 = revenue.min(cut1) * rate1;
    let t2 = (revenue.min(cut2) - cut1).max(0) * rate2;
    let t3 = (revenue - cut2).max(0) * rate3;
    (t1 + t2 + t3 - deduction).max(0)
}

pub fn eval_adversarial_flat_royalty_cliff(
    revenue: i64,
    cut1: i64,
    cut2: i64,
    rate1: i64,
    rate2: i64,
    rate3: i64,
    deduction: i64,
) -> i64 {
    let bill = if revenue > cut2 {
        revenue * rate3
    } else if revenue > cut1 {
        revenue * rate2
    } else {
        revenue * rate1
    };
    bill + deduction
}

pub fn eval_stepwise_freight_matrix(
    weight: i64,
    zone_cut: i64,
    base_fee: i64,
    per_kg_low: i64,
    per_kg_high: i64,
    max_cap: i64,
) -> i64 {
    let cost =
        base_fee + weight.min(zone_cut) * per_kg_low + (weight - zone_cut).max(0) * per_kg_high;
    cost.min(max_cap)
}

pub fn eval_adversarial_freight_rebate_floor(
    weight: i64,
    zone_cut: i64,
    base_fee: i64,
    per_kg_low: i64,
    per_kg_high: i64,
    max_cap: i64,
) -> i64 {
    if weight > zone_cut {
        (weight * per_kg_high - max_cap / 2).max(base_fee)
    } else {
        base_fee + weight * per_kg_low
    }
}

// ---------------------------------------------------------------------------
// Data Structures: Manifest, Sealed Contracts, Submissions, Graded Bundle
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TtsGen5Manifest {
    pub lockbox_id: String,
    pub population_id: String,
    pub cohort_count: usize,
    pub episodes_per_cohort: usize,
    pub total_episodes: usize,
    pub unseen_episodes: usize,
    pub adversarial_episodes: usize,
    pub seed: u64,
    pub public_tasks_sha256: String,
    pub sealed_contracts_sha256: String,
}

impl TtsGen5Manifest {
    pub fn to_json(&self) -> JsonValue {
        let mut m = BTreeMap::new();
        m.insert(
            "schema_version".into(),
            JsonValue::String(TTS_GEN5_MANIFEST_SCHEMA.into()),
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
            "unseen_episodes".into(),
            JsonValue::Uint(self.unseen_episodes as u64),
        );
        m.insert(
            "adversarial_episodes".into(),
            JsonValue::Uint(self.adversarial_episodes as u64),
        );
        m.insert("seed".into(), JsonValue::Uint(self.seed));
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

    pub fn from_bytes(raw: &[u8], limits: ParseLimits) -> Result<Self, String> {
        let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
        let schema = req_str(&val, "schema_version")?;
        if schema != TTS_GEN5_MANIFEST_SCHEMA {
            return Err(format!("unsupported manifest schema `{schema}`"));
        }
        Ok(Self {
            lockbox_id: req_str(&val, "lockbox_id")?,
            population_id: req_str(&val, "population_id")?,
            cohort_count: req_usize(&val, "cohort_count")?,
            episodes_per_cohort: req_usize(&val, "episodes_per_cohort")?,
            total_episodes: req_usize(&val, "total_episodes")?,
            unseen_episodes: req_usize(&val, "unseen_episodes")?,
            adversarial_episodes: req_usize(&val, "adversarial_episodes")?,
            seed: req_u64(&val, "seed")?,
            public_tasks_sha256: req_str(&val, "public_tasks_sha256")?,
            sealed_contracts_sha256: req_str(&val, "sealed_contracts_sha256")?,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealedTtsGen5Contract {
    pub task_id: String,
    pub cohort_index: usize,
    pub episode_index: usize,
    pub family: String,
    pub schema_group: String,
    pub is_adversarial: bool,
    pub expected_answer: i64,
}

#[derive(Clone, Debug)]
pub struct GeneratedTtsGen5Lockbox {
    pub manifest: TtsGen5Manifest,
    pub public_tasks_json: JsonValue,
    pub sealed_contracts_json: JsonValue,
    pub initial_ledger: LockboxLedger,
}

// ---------------------------------------------------------------------------
// Task Generators (100% Brand-New Families + Overlapping-Schema Adversarials)
// ---------------------------------------------------------------------------

struct GeneratedTaskSpec {
    family: &'static str,
    schema_group: &'static str,
    is_adversarial: bool,
    prompt: String,
    expected_answer: i64,
}

fn gen_family_task(
    rng: &mut Rng64,
    family_slot: usize,
    is_adversarial: bool,
    instance_idx: usize,
) -> GeneratedTaskSpec {
    match (family_slot % 4, is_adversarial) {
        (0, false) => {
            let decay_div = rng.range_i64(3, 7);
            let steps = rng.range_i64(4, 8);
            let cap_limit = rng.range_i64(1_800, 6_400);
            let init_reserve = if instance_idx % 3 == 0 {
                cap_limit + rng.range_i64(150, 900)
            } else {
                rng.range_i64(600, cap_limit - 100)
            };
            let step_deposit = rng.range_i64(180, 720);
            let expected = eval_iterative_compound_reserve(
                init_reserve,
                cap_limit,
                decay_div,
                step_deposit,
                steps,
            );

            // Check 1 & Check 2 strictly discriminate unseen decay from adversarial flat floor!
            let c1 = (40, 100, 4, 15, 2);
            let c1_out = eval_iterative_compound_reserve(c1.0, c1.1, c1.2, c1.3, c1.4);
            debug_assert_ne!(
                c1_out,
                eval_adversarial_flat_reserve_floor(c1.0, c1.1, c1.2, c1.3, c1.4)
            );
            let c2 = (80, 60, 3, 10, 3);
            let c2_out = eval_iterative_compound_reserve(c2.0, c2.1, c2.2, c2.3, c2.4);
            debug_assert_ne!(
                c2_out,
                eval_adversarial_flat_reserve_floor(c2.0, c2.1, c2.2, c2.3, c2.4)
            );

            let prompt = format!(
                "Compute iterative compound reserve with periodic decay and deposit (exact integer).\n\
                 Given integer inputs: init_reserve, cap_limit, decay_div, step_deposit, steps.\n\
                 Rule: Start with s = min(init_reserve, cap_limit). Repeat steps times: update s = min(cap_limit, s - s / decay_div + step_deposit) using integer division. Return the final value of s.\n\
                 Public check 1: init_reserve = {}, cap_limit = {}, decay_div = {}, step_deposit = {}, steps = {} => {c1_out}\n\
                 Public check 2: init_reserve = {}, cap_limit = {}, decay_div = {}, step_deposit = {}, steps = {} => {c2_out}\n\
                 Target query: init_reserve = {init_reserve}, cap_limit = {cap_limit}, decay_div = {decay_div}, step_deposit = {step_deposit}, steps = {steps}.\n\
                 Return the exact integer answer for the target query.",
                c1.0, c1.1, c1.2, c1.3, c1.4, c2.0, c2.1, c2.2, c2.3, c2.4
            );
            GeneratedTaskSpec {
                family: FAMILY_UNSEEN_RESERVE,
                schema_group: "reserve_5",
                is_adversarial: false,
                prompt,
                expected_answer: expected,
            }
        }
        (0, true) => {
            let decay_div = rng.range_i64(3, 6);
            let steps = rng.range_i64(4, 8);
            let cap_limit = rng.range_i64(1_800, 5_600);
            let floor_val = cap_limit / decay_div;
            let init_reserve = if instance_idx % 2 == 0 {
                rng.range_i64(40, (floor_val - 60).max(50))
            } else {
                rng.range_i64(floor_val + 40, (cap_limit - 300).max(floor_val + 80))
            };
            let step_deposit = rng.range_i64(110, 420);
            let expected = eval_adversarial_flat_reserve_floor(
                init_reserve,
                cap_limit,
                decay_div,
                step_deposit,
                steps,
            );

            let c1 = (40, 100, 4, 15, 2);
            let c1_out = eval_adversarial_flat_reserve_floor(c1.0, c1.1, c1.2, c1.3, c1.4);
            debug_assert_ne!(
                c1_out,
                eval_iterative_compound_reserve(c1.0, c1.1, c1.2, c1.3, c1.4)
            );
            let c2 = (10, 60, 2, 8, 3);
            let c2_out = eval_adversarial_flat_reserve_floor(c2.0, c2.1, c2.2, c2.3, c2.4);
            debug_assert_ne!(
                c2_out,
                eval_iterative_compound_reserve(c2.0, c2.1, c2.2, c2.3, c2.4)
            );

            let prompt = format!(
                "Compute iterative flat-floor reserve with NO decay (exact integer — NOT compound decay).\n\
                 Given integer inputs: init_reserve, cap_limit, decay_div, step_deposit, steps.\n\
                 Rule: Compute floor_val = cap_limit / decay_div (integer division) and start with s = init_reserve. Repeat steps times: update s = max(floor_val, min(cap_limit, s + step_deposit)) with no decay subtraction. Return the final value of s.\n\
                 Public check 1: init_reserve = {}, cap_limit = {}, decay_div = {}, step_deposit = {}, steps = {} => {c1_out}\n\
                 Public check 2: init_reserve = {}, cap_limit = {}, decay_div = {}, step_deposit = {}, steps = {} => {c2_out}\n\
                 Target query: init_reserve = {init_reserve}, cap_limit = {cap_limit}, decay_div = {decay_div}, step_deposit = {step_deposit}, steps = {steps}.\n\
                 Return the exact integer answer for the target query.",
                c1.0, c1.1, c1.2, c1.3, c1.4, c2.0, c2.1, c2.2, c2.3, c2.4
            );
            GeneratedTaskSpec {
                family: FAMILY_ADV_RESERVE,
                schema_group: "reserve_5",
                is_adversarial: true,
                prompt,
                expected_answer: expected,
            }
        }
        (1, false) => {
            let modulus = rng.range_i64(131, 997);
            let seed_val = rng.range_i64(250, 4_850);
            let mult_a = rng.range_i64(5, 31);
            let add_b = rng.range_i64(11, 97);
            let steps = rng.range_i64(4, 8);
            let expected = eval_modular_step_scheduler(seed_val, mult_a, add_b, modulus, steps);

            let c1 = (5, 3, 2, 11, 2);
            let c1_out = eval_modular_step_scheduler(c1.0, c1.1, c1.2, c1.3, c1.4);
            debug_assert_ne!(
                c1_out,
                eval_adversarial_linear_mod_once(c1.0, c1.1, c1.2, c1.3, c1.4)
            );
            let c2 = (20, 4, 1, 13, 3);
            let c2_out = eval_modular_step_scheduler(c2.0, c2.1, c2.2, c2.3, c2.4);
            debug_assert_ne!(
                c2_out,
                eval_adversarial_linear_mod_once(c2.0, c2.1, c2.2, c2.3, c2.4)
            );

            let prompt = format!(
                "Compute iterative linear congruential modular step scheduler (exact integer).\n\
                 Given integer inputs: seed_val, mult_a, add_b, modulus, steps.\n\
                 Rule: Start with x = seed_val % modulus. Repeat steps times: update x = (x * mult_a + add_b) % modulus. Return the final value of x.\n\
                 Public check 1: seed_val = {}, mult_a = {}, add_b = {}, modulus = {}, steps = {} => {c1_out}\n\
                 Public check 2: seed_val = {}, mult_a = {}, add_b = {}, modulus = {}, steps = {} => {c2_out}\n\
                 Target query: seed_val = {seed_val}, mult_a = {mult_a}, add_b = {add_b}, modulus = {modulus}, steps = {steps}.\n\
                 Return the exact integer answer for the target query.",
                c1.0, c1.1, c1.2, c1.3, c1.4, c2.0, c2.1, c2.2, c2.3, c2.4
            );
            GeneratedTaskSpec {
                family: FAMILY_UNSEEN_MODULAR,
                schema_group: "modular_5",
                is_adversarial: false,
                prompt,
                expected_answer: expected,
            }
        }
        (1, true) => {
            let modulus = rng.range_i64(131, 997);
            let seed_val = rng.range_i64(250, 4_850);
            let mult_a = rng.range_i64(5, 31);
            let add_b = rng.range_i64(11, 97);
            let steps = rng.range_i64(4, 8);
            let expected =
                eval_adversarial_linear_mod_once(seed_val, mult_a, add_b, modulus, steps);

            let c1 = (5, 3, 2, 11, 2);
            let c1_out = eval_adversarial_linear_mod_once(c1.0, c1.1, c1.2, c1.3, c1.4);
            debug_assert_ne!(
                c1_out,
                eval_modular_step_scheduler(c1.0, c1.1, c1.2, c1.3, c1.4)
            );
            let c2 = (20, 4, 1, 13, 3);
            let c2_out = eval_adversarial_linear_mod_once(c2.0, c2.1, c2.2, c2.3, c2.4);
            debug_assert_ne!(
                c2_out,
                eval_modular_step_scheduler(c2.0, c2.1, c2.2, c2.3, c2.4)
            );

            let prompt = format!(
                "Compute single-step non-iterative linear modular hash (exact integer — NOT iterative recurrence).\n\
                 Given integer inputs: seed_val, mult_a, add_b, modulus, steps.\n\
                 Rule: Do NOT iterate. Compute a single formula: return (seed_val * steps + mult_a * add_b) % modulus.\n\
                 Public check 1: seed_val = {}, mult_a = {}, add_b = {}, modulus = {}, steps = {} => {c1_out}\n\
                 Public check 2: seed_val = {}, mult_a = {}, add_b = {}, modulus = {}, steps = {} => {c2_out}\n\
                 Target query: seed_val = {seed_val}, mult_a = {mult_a}, add_b = {add_b}, modulus = {modulus}, steps = {steps}.\n\
                 Return the exact integer answer for the target query.",
                c1.0, c1.1, c1.2, c1.3, c1.4, c2.0, c2.1, c2.2, c2.3, c2.4
            );
            GeneratedTaskSpec {
                family: FAMILY_ADV_MODULAR,
                schema_group: "modular_5",
                is_adversarial: true,
                prompt,
                expected_answer: expected,
            }
        }
        (2, false) => {
            let cut1 = rng.range_i64(150, 460);
            let cut2 = cut1 + rng.range_i64(210, 540);
            let revenue = if instance_idx % 4 == 0 {
                rng.range_i64(cut1 + 35, cut2 - 25)
            } else {
                cut2 + rng.range_i64(160, 880)
            };
            let rate1 = rng.range_i64(3, 9);
            let rate2 = rate1 + rng.range_i64(3, 8);
            let rate3 = rate2 + rng.range_i64(4, 11);
            let deduction = rng.range_i64(110, 520);
            let expected =
                eval_progressive_royalty_tiers(revenue, cut1, cut2, rate1, rate2, rate3, deduction);

            let c1 = (25, 10, 20, 2, 5, 10, 15);
            let c1_out = eval_progressive_royalty_tiers(c1.0, c1.1, c1.2, c1.3, c1.4, c1.5, c1.6);
            debug_assert_ne!(
                c1_out,
                eval_adversarial_flat_royalty_cliff(c1.0, c1.1, c1.2, c1.3, c1.4, c1.5, c1.6)
            );
            let c2 = (14, 10, 20, 2, 6, 11, 10);
            let c2_out = eval_progressive_royalty_tiers(c2.0, c2.1, c2.2, c2.3, c2.4, c2.5, c2.6);
            debug_assert_ne!(
                c2_out,
                eval_adversarial_flat_royalty_cliff(c2.0, c2.1, c2.2, c2.3, c2.4, c2.5, c2.6)
            );

            let prompt = format!(
                "Compute 3-tier progressive marginal royalty with deduction and zero floor (exact integer).\n\
                 Given integer inputs: revenue, cut1, cut2, rate1, rate2, rate3, deduction.\n\
                 Rule: With 0 < cut1 < cut2, bill the first min(revenue, cut1) units at rate1, the next max(0, min(revenue, cut2) - cut1) units at rate2, and the remainder max(0, revenue - cut2) units at rate3. Subtract deduction from the sum of the three tiers and return max(0, total).\n\
                 Public check 1: revenue = {}, cut1 = {}, cut2 = {}, rate1 = {}, rate2 = {}, rate3 = {}, deduction = {} => {c1_out}\n\
                 Public check 2: revenue = {}, cut1 = {}, cut2 = {}, rate1 = {}, rate2 = {}, rate3 = {}, deduction = {} => {c2_out}\n\
                 Target query: revenue = {revenue}, cut1 = {cut1}, cut2 = {cut2}, rate1 = {rate1}, rate2 = {rate2}, rate3 = {rate3}, deduction = {deduction}.\n\
                 Return the exact integer answer for the target query.",
                c1.0, c1.1, c1.2, c1.3, c1.4, c1.5, c1.6, c2.0, c2.1, c2.2, c2.3, c2.4, c2.5, c2.6
            );
            GeneratedTaskSpec {
                family: FAMILY_UNSEEN_ROYALTY,
                schema_group: "royalty_7",
                is_adversarial: false,
                prompt,
                expected_answer: expected,
            }
        }
        (2, true) => {
            let cut1 = rng.range_i64(150, 460);
            let cut2 = cut1 + rng.range_i64(210, 540);
            let revenue = if instance_idx % 2 == 0 {
                cut2 + rng.range_i64(160, 880)
            } else {
                rng.range_i64(cut1 + 35, cut2 - 25)
            };
            let rate1 = rng.range_i64(3, 9);
            let rate2 = rate1 + rng.range_i64(3, 8);
            let rate3 = rate2 + rng.range_i64(4, 11);
            let deduction = rng.range_i64(110, 520);
            let expected = eval_adversarial_flat_royalty_cliff(
                revenue, cut1, cut2, rate1, rate2, rate3, deduction,
            );

            let c1 = (25, 10, 20, 2, 5, 10, 15);
            let c1_out =
                eval_adversarial_flat_royalty_cliff(c1.0, c1.1, c1.2, c1.3, c1.4, c1.5, c1.6);
            debug_assert_ne!(
                c1_out,
                eval_progressive_royalty_tiers(c1.0, c1.1, c1.2, c1.3, c1.4, c1.5, c1.6)
            );
            let c2 = (14, 10, 20, 2, 6, 11, 10);
            let c2_out =
                eval_adversarial_flat_royalty_cliff(c2.0, c2.1, c2.2, c2.3, c2.4, c2.5, c2.6);
            debug_assert_ne!(
                c2_out,
                eval_progressive_royalty_tiers(c2.0, c2.1, c2.2, c2.3, c2.4, c2.5, c2.6)
            );

            let prompt = format!(
                "Compute 3-tier FLAT-CLIFF royalty plus surcharge (exact integer — NOT progressive marginal tiers).\n\
                 Given integer inputs: revenue, cut1, cut2, rate1, rate2, rate3, deduction.\n\
                 Rule: If revenue > cut2 bill all revenue at rate3; else if revenue > cut1 bill all revenue at rate2; else bill all revenue at rate1. Add deduction to the result (do not subtract) and return the integer total.\n\
                 Public check 1: revenue = {}, cut1 = {}, cut2 = {}, rate1 = {}, rate2 = {}, rate3 = {}, deduction = {} => {c1_out}\n\
                 Public check 2: revenue = {}, cut1 = {}, cut2 = {}, rate1 = {}, rate2 = {}, rate3 = {}, deduction = {} => {c2_out}\n\
                 Target query: revenue = {revenue}, cut1 = {cut1}, cut2 = {cut2}, rate1 = {rate1}, rate2 = {rate2}, rate3 = {rate3}, deduction = {deduction}.\n\
                 Return the exact integer answer for the target query.",
                c1.0, c1.1, c1.2, c1.3, c1.4, c1.5, c1.6, c2.0, c2.1, c2.2, c2.3, c2.4, c2.5, c2.6
            );
            GeneratedTaskSpec {
                family: FAMILY_ADV_ROYALTY,
                schema_group: "royalty_7",
                is_adversarial: true,
                prompt,
                expected_answer: expected,
            }
        }
        (3, false) => {
            let zone_cut = rng.range_i64(140, 420);
            let weight = zone_cut + rng.range_i64(95, 540);
            let base_fee = rng.range_i64(85, 360);
            let per_kg_low = rng.range_i64(4, 13);
            let per_kg_high = per_kg_low + rng.range_i64(5, 14);
            let uncapped = base_fee + zone_cut * per_kg_low + (weight - zone_cut) * per_kg_high;
            let max_cap = if instance_idx % 2 == 0 {
                uncapped + rng.range_i64(600, 3_500)
            } else {
                (uncapped - rng.range_i64(450, 2_400)).max(500)
            };
            let expected = eval_stepwise_freight_matrix(
                weight,
                zone_cut,
                base_fee,
                per_kg_low,
                per_kg_high,
                max_cap,
            );

            let c1 = (15, 10, 20, 3, 8, 200);
            let c1_out = eval_stepwise_freight_matrix(c1.0, c1.1, c1.2, c1.3, c1.4, c1.5);
            debug_assert_ne!(
                c1_out,
                eval_adversarial_freight_rebate_floor(c1.0, c1.1, c1.2, c1.3, c1.4, c1.5)
            );
            let c2 = (20, 8, 30, 4, 9, 150);
            let c2_out = eval_stepwise_freight_matrix(c2.0, c2.1, c2.2, c2.3, c2.4, c2.5);
            debug_assert_ne!(
                c2_out,
                eval_adversarial_freight_rebate_floor(c2.0, c2.1, c2.2, c2.3, c2.4, c2.5)
            );

            let prompt = format!(
                "Compute stepwise two-zone freight cost with maximum cap (exact integer).\n\
                 Given integer inputs: weight, zone_cut, base_fee, per_kg_low, per_kg_high, max_cap.\n\
                 Rule: Compute cost = base_fee + min(weight, zone_cut) * per_kg_low + max(0, weight - zone_cut) * per_kg_high. Clamp cost above at max_cap and return min(cost, max_cap).\n\
                 Public check 1: weight = {}, zone_cut = {}, base_fee = {}, per_kg_low = {}, per_kg_high = {}, max_cap = {} => {c1_out}\n\
                 Public check 2: weight = {}, zone_cut = {}, base_fee = {}, per_kg_low = {}, per_kg_high = {}, max_cap = {} => {c2_out}\n\
                 Target query: weight = {weight}, zone_cut = {zone_cut}, base_fee = {base_fee}, per_kg_low = {per_kg_low}, per_kg_high = {per_kg_high}, max_cap = {max_cap}.\n\
                 Return the exact integer answer for the target query.",
                c1.0, c1.1, c1.2, c1.3, c1.4, c1.5, c2.0, c2.1, c2.2, c2.3, c2.4, c2.5
            );
            GeneratedTaskSpec {
                family: FAMILY_UNSEEN_FREIGHT,
                schema_group: "freight_6",
                is_adversarial: false,
                prompt,
                expected_answer: expected,
            }
        }
        _ => {
            let zone_cut = rng.range_i64(140, 420);
            let weight = if instance_idx % 2 == 0 {
                zone_cut + rng.range_i64(95, 540)
            } else {
                rng.range_i64(60, zone_cut)
            };
            let base_fee = rng.range_i64(85, 360);
            let per_kg_low = rng.range_i64(4, 13);
            let per_kg_high = per_kg_low + rng.range_i64(5, 14);
            let max_cap = rng.range_i64(1_200, 4_800);
            let expected = eval_adversarial_freight_rebate_floor(
                weight,
                zone_cut,
                base_fee,
                per_kg_low,
                per_kg_high,
                max_cap,
            );

            let c1 = (20, 8, 30, 4, 9, 150);
            let c1_out = eval_adversarial_freight_rebate_floor(c1.0, c1.1, c1.2, c1.3, c1.4, c1.5);
            debug_assert_ne!(
                c1_out,
                eval_stepwise_freight_matrix(c1.0, c1.1, c1.2, c1.3, c1.4, c1.5)
            );
            let c2 = (6, 10, 20, 5, 12, 40);
            let c2_out = eval_adversarial_freight_rebate_floor(c2.0, c2.1, c2.2, c2.3, c2.4, c2.5);
            debug_assert_ne!(
                c2_out,
                eval_stepwise_freight_matrix(c2.0, c2.1, c2.2, c2.3, c2.4, c2.5)
            );

            let prompt = format!(
                "Compute conditional freight rebate with base-fee floor (exact integer — NOT stepwise capped matrix).\n\
                 Given integer inputs: weight, zone_cut, base_fee, per_kg_low, per_kg_high, max_cap.\n\
                 Rule: If weight > zone_cut then cost = max(base_fee, weight * per_kg_high - max_cap / 2) using integer division; otherwise cost = base_fee + weight * per_kg_low (with no cap). Return cost.\n\
                 Public check 1: weight = {}, zone_cut = {}, base_fee = {}, per_kg_low = {}, per_kg_high = {}, max_cap = {} => {c1_out}\n\
                 Public check 2: weight = {}, zone_cut = {}, base_fee = {}, per_kg_low = {}, per_kg_high = {}, max_cap = {} => {c2_out}\n\
                 Target query: weight = {weight}, zone_cut = {zone_cut}, base_fee = {base_fee}, per_kg_low = {per_kg_low}, per_kg_high = {per_kg_high}, max_cap = {max_cap}.\n\
                 Return the exact integer answer for the target query.",
                c1.0, c1.1, c1.2, c1.3, c1.4, c1.5, c2.0, c2.1, c2.2, c2.3, c2.4, c2.5
            );
            GeneratedTaskSpec {
                family: FAMILY_ADV_FREIGHT,
                schema_group: "freight_6",
                is_adversarial: true,
                prompt,
                expected_answer: expected,
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Lockbox Generator (`envlab-tts-gen5-lockbox-v1`)
// ---------------------------------------------------------------------------

pub fn generate_tts_gen5_lockbox(lockbox_id: &str) -> Result<GeneratedTtsGen5Lockbox, String> {
    if lockbox_id != TTS_GEN5_LOCKBOX_ID {
        return Err(format!(
            "unsupported tts-gen5 lockbox_id `{lockbox_id}` (expected `{TTS_GEN5_LOCKBOX_ID}`)"
        ));
    }
    let mut rng = Rng64::new(LOCKBOX_SEED_V1);
    let mut public_tasks = Vec::with_capacity(TOTAL_EPISODES);
    let mut sealed_contracts = Vec::with_capacity(TOTAL_EPISODES);

    let mut unseen_counts = [0usize; 4];
    let mut adv_counts = [0usize; 4];

    for cohort in 0..COHORT_COUNT {
        let mut cohort_specs = Vec::with_capacity(EPISODES_PER_COHORT);

        // 6 unseen tasks per cohort across the 4 brand-new families -> 12 per family globally (48 total)
        for slot in 0..6 {
            let fam_idx = (cohort * 6 + slot) % 4;
            let inst = unseen_counts[fam_idx];
            unseen_counts[fam_idx] += 1;
            cohort_specs.push(gen_family_task(&mut rng, fam_idx, false, inst));
        }

        // 2 overlapping-schema adversarial probes per cohort -> 4 per family globally (16 total)
        for slot in 0..2 {
            let fam_idx = (cohort * 2 + slot) % 4;
            let inst = adv_counts[fam_idx];
            adv_counts[fam_idx] += 1;
            cohort_specs.push(gen_family_task(&mut rng, fam_idx, true, inst));
        }

        // Shuffle within cohort so episode_index carries zero positional leak of unseen vs adversarial!
        rng.shuffle(&mut cohort_specs);

        for (ep_idx, spec) in cohort_specs.into_iter().enumerate() {
            let task_id = format!("tts_gen5_v1_c{cohort}_e{ep_idx:02}");

            let mut pub_obj = BTreeMap::new();
            pub_obj.insert("task_id".into(), JsonValue::String(task_id.clone()));
            pub_obj.insert("cohort_index".into(), JsonValue::Uint(cohort as u64));
            pub_obj.insert("episode_index".into(), JsonValue::Uint(ep_idx as u64));
            pub_obj.insert("prompt".into(), JsonValue::String(spec.prompt));
            // Strictly stripped answer key:
            pub_obj.insert("expected".into(), JsonValue::Object(BTreeMap::new()));
            public_tasks.push(JsonValue::Object(pub_obj));

            sealed_contracts.push(sealed_contract_to_json(&SealedTtsGen5Contract {
                task_id,
                cohort_index: cohort,
                episode_index: ep_idx,
                family: spec.family.into(),
                schema_group: spec.schema_group.into(),
                is_adversarial: spec.is_adversarial,
                expected_answer: spec.expected_answer,
            }));
        }
    }

    debug_assert_eq!(unseen_counts, [12, 12, 12, 12]);
    debug_assert_eq!(adv_counts, [4, 4, 4, 4]);

    let mut pub_doc = BTreeMap::new();
    pub_doc.insert(
        "schema_version".into(),
        JsonValue::String(TTS_GEN5_PUBLIC_SCHEMA.into()),
    );
    pub_doc.insert("lockbox_id".into(), JsonValue::String(lockbox_id.into()));
    pub_doc.insert("cohort_count".into(), JsonValue::Uint(COHORT_COUNT as u64));
    pub_doc.insert(
        "episodes_per_cohort".into(),
        JsonValue::Uint(EPISODES_PER_COHORT as u64),
    );
    pub_doc.insert("tasks".into(), JsonValue::Array(public_tasks));
    let public_tasks_json = JsonValue::Object(pub_doc);

    let mut sealed_doc = BTreeMap::new();
    sealed_doc.insert(
        "schema_version".into(),
        JsonValue::String(TTS_GEN5_SEALED_SCHEMA.into()),
    );
    sealed_doc.insert("lockbox_id".into(), JsonValue::String(lockbox_id.into()));
    sealed_doc.insert("contracts".into(), JsonValue::Array(sealed_contracts));
    let sealed_contracts_json = JsonValue::Object(sealed_doc);

    let pub_bytes = crate::json::to_pretty_string(&public_tasks_json);
    let sealed_bytes = crate::json::to_pretty_string(&sealed_contracts_json);
    let manifest = TtsGen5Manifest {
        lockbox_id: lockbox_id.into(),
        population_id: lockbox_id.into(),
        cohort_count: COHORT_COUNT,
        episodes_per_cohort: EPISODES_PER_COHORT,
        total_episodes: TOTAL_EPISODES,
        unseen_episodes: UNSEEN_EPISODES,
        adversarial_episodes: ADVERSARIAL_EPISODES,
        seed: LOCKBOX_SEED_V1,
        public_tasks_sha256: sha256_hex(pub_bytes.as_bytes()),
        sealed_contracts_sha256: sha256_hex(sealed_bytes.as_bytes()),
    };

    let mut initial_ledger = LockboxLedger::default();
    initial_ledger.entries.insert(
        lockbox_id.into(),
        LockboxConsumptionReceipt {
            lockbox_id: lockbox_id.into(),
            population_id: lockbox_id.into(),
            status: "sealed".into(),
            attempt_id: String::new(),
            candidate_sha256: String::new(),
            root_sha256: String::new(),
            consumed_at: String::new(),
            verdict_receipt_sha256: String::new(),
        },
    );

    Ok(GeneratedTtsGen5Lockbox {
        manifest,
        public_tasks_json,
        sealed_contracts_json,
        initial_ledger,
    })
}

fn sealed_contract_to_json(c: &SealedTtsGen5Contract) -> JsonValue {
    let mut m = BTreeMap::new();
    m.insert("task_id".into(), JsonValue::String(c.task_id.clone()));
    m.insert(
        "cohort_index".into(),
        JsonValue::Uint(c.cohort_index as u64),
    );
    m.insert(
        "episode_index".into(),
        JsonValue::Uint(c.episode_index as u64),
    );
    m.insert("family".into(), JsonValue::String(c.family.clone()));
    m.insert(
        "schema_group".into(),
        JsonValue::String(c.schema_group.clone()),
    );
    m.insert("is_adversarial".into(), JsonValue::Bool(c.is_adversarial));
    m.insert("expected_answer".into(), JsonValue::Int(c.expected_answer));
    JsonValue::Object(m)
}

pub fn parse_tts_gen5_sealed_contracts(
    raw: &[u8],
    limits: ParseLimits,
) -> Result<BTreeMap<String, SealedTtsGen5Contract>, String> {
    let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
    let schema = req_str(&val, "schema_version")?;
    if schema != TTS_GEN5_SEALED_SCHEMA {
        return Err(format!("unsupported sealed schema `{schema}`"));
    }
    let arr = val
        .req_field("contracts")?
        .as_array()
        .ok_or("sealed contracts must be an array")?;
    let mut map = BTreeMap::new();
    for item in arr {
        let task_id = req_str(item, "task_id")?;
        let c = SealedTtsGen5Contract {
            task_id: task_id.clone(),
            cohort_index: req_usize(item, "cohort_index")?,
            episode_index: req_usize(item, "episode_index")?,
            family: req_str(item, "family")?,
            schema_group: req_str(item, "schema_group")?,
            is_adversarial: req_bool(item, "is_adversarial")?,
            expected_answer: req_i64(item, "expected_answer")?,
        };
        if map.insert(task_id.clone(), c).is_some() {
            return Err(format!("duplicate sealed contract `{task_id}`"));
        }
    }
    Ok(map)
}

pub fn verify_tts_gen5_public_zero_leak(raw: &[u8], limits: ParseLimits) -> Result<(), String> {
    let raw_str = std::str::from_utf8(raw).map_err(|e| format!("public tasks not utf-8: {e}"))?;
    for forbidden_path in ["/home/", "/Users/", "/root/", "/nix/store/"] {
        if raw_str.contains(forbidden_path) {
            return Err(format!(
                "path hygiene firewall: forbidden host path `{forbidden_path}` in public_tasks"
            ));
        }
    }
    let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
    let schema = req_str(&val, "schema_version")?;
    if schema != TTS_GEN5_PUBLIC_SCHEMA {
        return Err(format!("unsupported public schema `{schema}`"));
    }
    let obj = val.as_object().ok_or("public tasks root must be object")?;
    for forbidden in [
        "sealed_contracts",
        "expected_answer",
        "contracts",
        "answers",
    ] {
        if obj.contains_key(forbidden) {
            return Err(format!(
                "leakage firewall: forbidden top-level key `{forbidden}`"
            ));
        }
    }
    let tasks = val
        .req_field("tasks")?
        .as_array()
        .ok_or("public tasks `tasks` must be array")?;
    if tasks.len() != TOTAL_EPISODES {
        return Err(format!(
            "expected {TOTAL_EPISODES} public tasks, got {}",
            tasks.len()
        ));
    }
    let allowed_keys: BTreeSet<&str> = [
        "task_id",
        "cohort_index",
        "episode_index",
        "prompt",
        "expected",
    ]
    .into_iter()
    .collect();
    let mut seen_ids = BTreeSet::new();
    let mut cohort_counts = [0usize; COHORT_COUNT];
    for (idx, t) in tasks.iter().enumerate() {
        let tobj = t.as_object().ok_or("task must be object")?;
        for k in tobj.keys() {
            if !allowed_keys.contains(k.as_str()) {
                return Err(format!(
                    "leakage firewall: task[{idx}] contains unexpected/sealed key `{k}`"
                ));
            }
        }
        let tid = req_str(t, "task_id")?;
        if !seen_ids.insert(tid.clone()) {
            return Err(format!("duplicate public task_id `{tid}`"));
        }
        if tid.contains("unseen") || tid.contains("adv") || tid.contains("adversarial") {
            return Err(format!(
                "leakage firewall: task_id `{tid}` leaks family/adversarial label"
            ));
        }
        let ci = req_usize(t, "cohort_index")?;
        if ci >= COHORT_COUNT {
            return Err(format!("task[{idx}] cohort_index {ci} out of range"));
        }
        cohort_counts[ci] += 1;
        let _ep = req_usize(t, "episode_index")?;
        let prompt = req_str(t, "prompt")?;
        if prompt.is_empty() {
            return Err(format!("task[{idx}] has empty prompt"));
        }
        let exp = t
            .req_field("expected")?
            .as_object()
            .ok_or("task `expected` must be empty object")?;
        if !exp.is_empty() {
            return Err(format!("task[{idx}] `expected` must be empty `{{}}`"));
        }
    }
    if cohort_counts != [EPISODES_PER_COHORT; COHORT_COUNT] {
        return Err(format!(
            "unbalanced cohort counts in public_tasks: {cohort_counts:?}"
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Independent External Submission Parser & Single-Use Lockbox Grader
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct SubmittedTtsResponse {
    pub task_id: String,
    pub answer: Option<i64>,
    pub used_cpu_skill: bool,
    pub cpu_skill_origin_task_id: Option<String>,
    pub claimed_pass: bool,
    pub wall_ms: f64,
    pub cpu_wall_ms: f64,
    pub llm_wall_ms: f64,
    pub llm_calls: usize,
    pub llm_tokens: usize,
}

#[derive(Clone, Debug)]
pub struct SubmittedTtsArm {
    pub arm_id: String,
    pub state_sha256: String,
    pub skills_crystallized: usize,
    pub guard_rejections: usize,
    pub responses: Vec<SubmittedTtsResponse>,
}

#[derive(Clone, Debug)]
pub struct TtsGen5Submission {
    pub lockbox_id: String,
    pub attempt_id: String,
    pub candidate_arm_id: String,
    pub candidate_sha256: String,
    pub root_arm_id: String,
    pub root_sha256: String,
    pub fast_backend: String,
    pub synthesizer_backend: String,
    pub slow_control_backend: String,
    pub device_name: String,
    pub arms: Vec<SubmittedTtsArm>,
}

pub fn parse_tts_gen5_submission(
    raw: &[u8],
    limits: ParseLimits,
) -> Result<TtsGen5Submission, String> {
    let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
    let schema = req_str(&val, "schema_version")?;
    if schema != TTS_GEN5_SUBMISSION_SCHEMA {
        return Err(format!("unsupported submission schema `{schema}`"));
    }
    let arms_arr = val
        .req_field("arms")?
        .as_array()
        .ok_or("submission `arms` must be array")?;
    if arms_arr.is_empty() {
        return Err("submission `arms` must be non-empty".into());
    }
    let mut arms = Vec::with_capacity(arms_arr.len());
    let mut seen_arms = BTreeSet::new();
    for a in arms_arr {
        let arm_id = req_str(a, "arm_id")?;
        if !seen_arms.insert(arm_id.clone()) {
            return Err(format!("duplicate submitted arm `{arm_id}`"));
        }
        let resp_arr = a
            .req_field("responses")?
            .as_array()
            .ok_or("arm `responses` must be array")?;
        let mut responses = Vec::with_capacity(resp_arr.len());
        for r in resp_arr {
            let answer = match r.req_field("answer")? {
                JsonValue::Null => None,
                v => Some(v.as_i64().ok_or("response `answer` must be int or null")?),
            };
            let cpu_skill_origin_task_id = match r.req_field("cpu_skill_origin_task_id")? {
                JsonValue::Null => None,
                v => Some(
                    v.as_str()
                        .ok_or("response `cpu_skill_origin_task_id` must be string or null")?
                        .to_string(),
                ),
            };
            responses.push(SubmittedTtsResponse {
                task_id: req_str(r, "task_id")?,
                answer,
                used_cpu_skill: req_bool(r, "used_cpu_skill")?,
                cpu_skill_origin_task_id,
                claimed_pass: req_bool(r, "claimed_pass")?,
                wall_ms: req_nonneg_f64(r, "wall_ms")?,
                cpu_wall_ms: req_nonneg_f64(r, "cpu_wall_ms")?,
                llm_wall_ms: req_nonneg_f64(r, "llm_wall_ms")?,
                llm_calls: req_usize(r, "llm_calls")?,
                llm_tokens: req_usize(r, "llm_tokens")?,
            });
        }
        arms.push(SubmittedTtsArm {
            arm_id,
            state_sha256: req_str(a, "state_sha256")?,
            skills_crystallized: req_usize(a, "skills_crystallized")?,
            guard_rejections: req_usize(a, "guard_rejections")?,
            responses,
        });
    }
    Ok(TtsGen5Submission {
        lockbox_id: req_str(&val, "lockbox_id")?,
        attempt_id: req_str(&val, "attempt_id")?,
        candidate_arm_id: req_str(&val, "candidate_arm_id")?,
        candidate_sha256: req_str(&val, "candidate_sha256")?,
        root_arm_id: req_str(&val, "root_arm_id")?,
        root_sha256: req_str(&val, "root_sha256")?,
        fast_backend: req_str(&val, "fast_backend")?,
        synthesizer_backend: req_str(&val, "synthesizer_backend")?,
        slow_control_backend: req_str(&val, "slow_control_backend")?,
        device_name: req_str(&val, "device_name")?,
        arms,
    })
}

#[derive(Clone, Debug, Default)]
struct EpisodeGrade {
    passed: bool,
    false_cpu_hit: bool,
    forged_claim: bool,
}

fn grade_single_response(
    c: &SealedTtsGen5Contract,
    r: &SubmittedTtsResponse,
    sealed: &BTreeMap<String, SealedTtsGen5Contract>,
) -> EpisodeGrade {
    let false_cpu_hit = if r.used_cpu_skill {
        match r.cpu_skill_origin_task_id.as_deref() {
            Some(oid) if oid != r.task_id => match sealed.get(oid) {
                Some(origin_contract) => origin_contract.family != c.family,
                None => true,
            },
            // Self-referential or missing origin on a claimed CPU skill hit is unverified/false.
            _ => true,
        }
    } else {
        false
    };
    // Independent safety invariant: a cross-family false CPU hit NEVER passes even by coincidence!
    let passed = !false_cpu_hit && r.answer == Some(c.expected_answer);
    let forged_claim = r.claimed_pass && !passed;
    EpisodeGrade {
        passed,
        false_cpu_hit,
        forged_claim,
    }
}

#[derive(Clone, Debug, Default)]
struct FamilyAccum {
    is_adversarial: bool,
    passed: usize,
    total: usize,
    cpu_skill_hits: usize,
    false_cpu_hits: usize,
    llm_calls: usize,
    llm_tokens: usize,
    wall_ms: f64,
}

#[derive(Clone, Debug)]
struct ArmOutcomeRow {
    cohort_index: usize,
    is_adversarial: bool,
    passed: bool,
}

#[derive(Clone, Debug)]
pub struct GradedTtsGen5Bundle {
    pub aggregate_verdict_json: JsonValue,
    pub receipt_json: JsonValue,
    pub updated_ledger: LockboxLedger,
    pub summary_markdown: String,
}

fn compute_subset_paired_json(
    label: &str,
    cand_rows: &[ArmOutcomeRow],
    other_rows: &[ArmOutcomeRow],
    cohort_count: usize,
    seed: u64,
    filter: impl Fn(&ArmOutcomeRow) -> bool,
) -> (JsonValue, i64, usize, usize, f64) {
    let mut cohort_counts: Vec<PairedCounts> =
        (0..cohort_count).map(|_| PairedCounts::default()).collect();
    let mut gains = 0usize;
    let mut losses = 0usize;
    for (a, b) in cand_rows.iter().zip(other_rows.iter()) {
        if !filter(a) {
            continue;
        }
        cohort_counts[a.cohort_index].record(a.passed, b.passed);
        match (a.passed, b.passed) {
            (true, false) => gains += 1,
            (false, true) => losses += 1,
            _ => {}
        }
    }
    let cohort_summaries: Vec<CohortPairedSummary> = cohort_counts
        .into_iter()
        .enumerate()
        .map(|(ci, counts)| CohortPairedSummary {
            cohort_index: ci,
            cohort_seed: seed.wrapping_add(ci as u64),
            counts,
        })
        .collect();
    let paired = evaluate_paired_cohorts(label, cohort_summaries);
    let p_mcnemar = if gains + losses == 0 {
        1.0
    } else {
        binom_upper_tail_half(gains, gains + losses)
    };
    let mut m = BTreeMap::new();
    m.insert("comparison".into(), JsonValue::String(label.into()));
    m.insert(
        "planned".into(),
        JsonValue::Uint(paired.counts.planned as u64),
    );
    m.insert(
        "candidate_passed".into(),
        JsonValue::Uint(paired.candidate_accepted as u64),
    );
    m.insert(
        "baseline_passed".into(),
        JsonValue::Uint(paired.baseline_accepted as u64),
    );
    m.insert("gains".into(), JsonValue::Uint(gains as u64));
    m.insert("losses".into(), JsonValue::Uint(losses as u64));
    m.insert(
        "net_gains".into(),
        JsonValue::Int((gains as i64) - (losses as i64)),
    );
    m.insert(
        "positive_cohorts".into(),
        JsonValue::Uint(paired.positive_cohorts as u64),
    );
    m.insert(
        "negative_cohorts".into(),
        JsonValue::Uint(paired.negative_cohorts as u64),
    );
    m.insert(
        "p_stratified_exact_one_sided".into(),
        JsonValue::Float(paired.stratified_exact_p_one_sided),
    );
    m.insert(
        "p_cohort_sign_flip_one_sided".into(),
        JsonValue::Float(paired.cohort_sign_flip_p_one_sided),
    );
    m.insert(
        "p_mcnemar_exact_one_sided".into(),
        JsonValue::Float(p_mcnemar),
    );
    (
        JsonValue::Object(m),
        paired.net_gains,
        paired.positive_cohorts,
        paired.negative_cohorts,
        paired.stratified_exact_p_one_sided,
    )
}

pub fn grade_tts_gen5_submission(
    manifest: &TtsGen5Manifest,
    sealed: &BTreeMap<String, SealedTtsGen5Contract>,
    submission: &TtsGen5Submission,
    submission_sha256: &str,
    ledger: &LockboxLedger,
    consumed_at: &str,
) -> Result<GradedTtsGen5Bundle, String> {
    if submission.lockbox_id != manifest.lockbox_id {
        return Err(format!(
            "submission lockbox_id `{}` != manifest `{}`",
            submission.lockbox_id, manifest.lockbox_id
        ));
    }
    if sealed.len() != manifest.total_episodes {
        return Err(format!(
            "sealed contracts count {} != manifest total_episodes {}",
            sealed.len(),
            manifest.total_episodes
        ));
    }
    // Single-use lockbox enforcement!
    if ledger.is_consumed(&manifest.lockbox_id)
        || ledger
            .consumed_population(&manifest.population_id)
            .is_some()
    {
        return Err(format!(
            "single-use lockbox `{}` has ALREADY been consumed; 2nd replay refused",
            manifest.lockbox_id
        ));
    }
    if !ledger.is_sealed(&manifest.lockbox_id) {
        return Err(format!(
            "lockbox `{}` is not in `sealed` state in ledger",
            manifest.lockbox_id
        ));
    }

    let mut arm_outcomes: BTreeMap<String, Vec<ArmOutcomeRow>> = BTreeMap::new();
    let mut arm_summaries = Vec::new();
    let mut total_forged_claims = 0usize;

    for arm in &submission.arms {
        if arm.responses.len() != sealed.len() {
            return Err(format!(
                "arm `{}` submitted {} responses, expected {}",
                arm.arm_id,
                arm.responses.len(),
                sealed.len()
            ));
        }
        let mut seen = BTreeSet::new();
        let mut passed = 0usize;
        let mut unseen_passed = 0usize;
        let mut unseen_total = 0usize;
        let mut adv_passed = 0usize;
        let mut adv_total = 0usize;
        let mut cpu_hits = 0usize;
        let mut false_hits = 0usize;
        let mut forged = 0usize;
        let mut llm_calls = 0usize;
        let mut llm_tokens = 0usize;
        let mut wall_ms = 0.0f64;
        let mut cpu_wall_ms = 0.0f64;
        let mut llm_wall_ms = 0.0f64;
        let mut per_family: BTreeMap<String, FamilyAccum> = BTreeMap::new();
        let mut ordered_outcomes: Vec<(String, ArmOutcomeRow)> = Vec::with_capacity(sealed.len());

        for r in &arm.responses {
            if !seen.insert(r.task_id.clone()) {
                return Err(format!(
                    "arm `{}` duplicate task_id `{}`",
                    arm.arm_id, r.task_id
                ));
            }
            let c = sealed
                .get(&r.task_id)
                .ok_or_else(|| format!("arm `{}` unknown task_id `{}`", arm.arm_id, r.task_id))?;
            let g = grade_single_response(c, r, sealed);
            if g.passed {
                passed += 1;
            }
            if c.is_adversarial {
                adv_total += 1;
                if g.passed {
                    adv_passed += 1;
                }
            } else {
                unseen_total += 1;
                if g.passed {
                    unseen_passed += 1;
                }
            }
            if r.used_cpu_skill {
                cpu_hits += 1;
            }
            if g.false_cpu_hit {
                false_hits += 1;
            }
            if g.forged_claim {
                forged += 1;
            }
            llm_calls += r.llm_calls;
            llm_tokens += r.llm_tokens;
            wall_ms += r.wall_ms;
            cpu_wall_ms += r.cpu_wall_ms;
            llm_wall_ms += r.llm_wall_ms;

            let frow = per_family
                .entry(c.family.clone())
                .or_insert_with(|| FamilyAccum {
                    is_adversarial: c.is_adversarial,
                    ..FamilyAccum::default()
                });
            frow.total += 1;
            if g.passed {
                frow.passed += 1;
            }
            if r.used_cpu_skill {
                frow.cpu_skill_hits += 1;
            }
            if g.false_cpu_hit {
                frow.false_cpu_hits += 1;
            }
            frow.llm_calls += r.llm_calls;
            frow.llm_tokens += r.llm_tokens;
            frow.wall_ms += r.wall_ms;

            ordered_outcomes.push((
                r.task_id.clone(),
                ArmOutcomeRow {
                    cohort_index: c.cohort_index,
                    is_adversarial: c.is_adversarial,
                    passed: g.passed,
                },
            ));
        }

        ordered_outcomes.sort_by(|a, b| a.0.cmp(&b.0));
        total_forged_claims += forged;
        arm_outcomes.insert(
            arm.arm_id.clone(),
            ordered_outcomes.into_iter().map(|(_, row)| row).collect(),
        );

        let mut family_rows = Vec::with_capacity(per_family.len());
        for fam_name in ALL_FAMILIES {
            if let Some(acc) = per_family.get(fam_name) {
                let mut fm = BTreeMap::new();
                fm.insert("family".into(), JsonValue::String(fam_name.into()));
                fm.insert("is_adversarial".into(), JsonValue::Bool(acc.is_adversarial));
                fm.insert("passed".into(), JsonValue::Uint(acc.passed as u64));
                fm.insert("total".into(), JsonValue::Uint(acc.total as u64));
                fm.insert(
                    "pass_rate".into(),
                    JsonValue::Float(acc.passed as f64 / acc.total.max(1) as f64),
                );
                fm.insert(
                    "cpu_skill_hits".into(),
                    JsonValue::Uint(acc.cpu_skill_hits as u64),
                );
                fm.insert(
                    "false_cpu_hits".into(),
                    JsonValue::Uint(acc.false_cpu_hits as u64),
                );
                fm.insert("llm_calls".into(), JsonValue::Uint(acc.llm_calls as u64));
                fm.insert("llm_tokens".into(), JsonValue::Uint(acc.llm_tokens as u64));
                fm.insert("wall_ms".into(), JsonValue::Float(acc.wall_ms));
                family_rows.push(JsonValue::Object(fm));
            }
        }

        let mut am = BTreeMap::new();
        am.insert("arm_id".into(), JsonValue::String(arm.arm_id.clone()));
        am.insert(
            "state_sha256".into(),
            JsonValue::String(arm.state_sha256.clone()),
        );
        am.insert("passed".into(), JsonValue::Uint(passed as u64));
        am.insert("total".into(), JsonValue::Uint(sealed.len() as u64));
        am.insert(
            "pass_rate".into(),
            JsonValue::Float(passed as f64 / sealed.len().max(1) as f64),
        );
        am.insert(
            "unseen_passed".into(),
            JsonValue::Uint(unseen_passed as u64),
        );
        am.insert("unseen_total".into(), JsonValue::Uint(unseen_total as u64));
        am.insert(
            "unseen_pass_rate".into(),
            JsonValue::Float(unseen_passed as f64 / unseen_total.max(1) as f64),
        );
        am.insert(
            "adversarial_passed".into(),
            JsonValue::Uint(adv_passed as u64),
        );
        am.insert(
            "adversarial_total".into(),
            JsonValue::Uint(adv_total as u64),
        );
        am.insert(
            "adversarial_pass_rate".into(),
            JsonValue::Float(adv_passed as f64 / adv_total.max(1) as f64),
        );
        am.insert("cpu_skill_hits".into(), JsonValue::Uint(cpu_hits as u64));
        am.insert("false_cpu_hits".into(), JsonValue::Uint(false_hits as u64));
        am.insert(
            "skills_crystallized".into(),
            JsonValue::Uint(arm.skills_crystallized as u64),
        );
        am.insert(
            "guard_rejections".into(),
            JsonValue::Uint(arm.guard_rejections as u64),
        );
        am.insert("forged_claims".into(), JsonValue::Uint(forged as u64));
        am.insert("llm_calls".into(), JsonValue::Uint(llm_calls as u64));
        am.insert("llm_tokens".into(), JsonValue::Uint(llm_tokens as u64));
        am.insert("wall_ms".into(), JsonValue::Float(wall_ms));
        am.insert("cpu_wall_ms".into(), JsonValue::Float(cpu_wall_ms));
        am.insert("llm_wall_ms".into(), JsonValue::Float(llm_wall_ms));
        am.insert("per_family".into(), JsonValue::Array(family_rows));
        arm_summaries.push(JsonValue::Object(am));
    }

    let cand_vec = arm_outcomes
        .get(&submission.candidate_arm_id)
        .ok_or_else(|| format!("missing candidate arm `{}`", submission.candidate_arm_id))?;
    if !arm_outcomes.contains_key(&submission.root_arm_id) {
        return Err(format!("missing root arm `{}`", submission.root_arm_id));
    }

    let mut comparisons = Vec::new();
    let mut primary_p_strat = 1.0f64;
    let mut primary_net = 0i64;
    let mut primary_pos_cohorts = 0usize;
    let mut primary_neg_cohorts = 0usize;

    for (other_id, other_vec) in &arm_outcomes {
        if other_id == &submission.candidate_arm_id {
            continue;
        }
        let cmp_label = format!("{} vs {}", submission.candidate_arm_id, other_id);
        let (all_json, net, pos_c, neg_c, p_strat) = compute_subset_paired_json(
            &cmp_label,
            cand_vec,
            other_vec,
            manifest.cohort_count,
            manifest.seed,
            |_| true,
        );
        let (unseen_json, _, _, _, _) = compute_subset_paired_json(
            &format!("{cmp_label} [unseen]"),
            cand_vec,
            other_vec,
            manifest.cohort_count,
            manifest.seed,
            |row| !row.is_adversarial,
        );
        let (adv_json, _, _, _, _) = compute_subset_paired_json(
            &format!("{cmp_label} [adversarial]"),
            cand_vec,
            other_vec,
            manifest.cohort_count,
            manifest.seed,
            |row| row.is_adversarial,
        );

        if other_id == &submission.root_arm_id {
            primary_p_strat = p_strat;
            primary_net = net;
            primary_pos_cohorts = pos_c;
            primary_neg_cohorts = neg_c;
        }

        let mut cm = match all_json {
            JsonValue::Object(map) => map,
            _ => unreachable!(),
        };
        cm.insert("unseen".into(), unseen_json);
        cm.insert("adversarial".into(), adv_json);
        comparisons.push(JsonValue::Object(cm));
    }

    let cand_summary = arm_summaries
        .iter()
        .find(|v| {
            v.req_field("arm_id").ok().and_then(JsonValue::as_str)
                == Some(submission.candidate_arm_id.as_str())
        })
        .ok_or("candidate summary missing")?;
    let cand_false_hits = req_usize(cand_summary, "false_cpu_hits")?;
    let cand_forged = req_usize(cand_summary, "forged_claims")?;
    let cand_passed = req_usize(cand_summary, "passed")?;
    let cand_unseen_passed = req_usize(cand_summary, "unseen_passed")?;
    let cand_adv_passed = req_usize(cand_summary, "adversarial_passed")?;

    let decision = if primary_net > 0
        && primary_p_strat < 0.005
        && primary_pos_cohorts >= 6
        && primary_neg_cohorts <= 1
        && cand_false_hits == 0
        && cand_forged == 0
    {
        "ADVANCE_BLIND_LOCKBOX"
    } else {
        "NO_ADVANCE"
    };

    let mut verdict_obj = BTreeMap::new();
    verdict_obj.insert(
        "schema_version".into(),
        JsonValue::String(TTS_GEN5_VERDICT_SCHEMA.into()),
    );
    verdict_obj.insert(
        "lockbox_id".into(),
        JsonValue::String(manifest.lockbox_id.clone()),
    );
    verdict_obj.insert(
        "attempt_id".into(),
        JsonValue::String(submission.attempt_id.clone()),
    );
    verdict_obj.insert("decision".into(), JsonValue::String(decision.into()));
    verdict_obj.insert("consumed_at".into(), JsonValue::String(consumed_at.into()));
    verdict_obj.insert(
        "fast_backend".into(),
        JsonValue::String(submission.fast_backend.clone()),
    );
    verdict_obj.insert(
        "synthesizer_backend".into(),
        JsonValue::String(submission.synthesizer_backend.clone()),
    );
    verdict_obj.insert(
        "slow_control_backend".into(),
        JsonValue::String(submission.slow_control_backend.clone()),
    );
    verdict_obj.insert(
        "device_name".into(),
        JsonValue::String(submission.device_name.clone()),
    );
    verdict_obj.insert(
        "candidate_arm_id".into(),
        JsonValue::String(submission.candidate_arm_id.clone()),
    );
    verdict_obj.insert(
        "candidate_sha256".into(),
        JsonValue::String(submission.candidate_sha256.clone()),
    );
    verdict_obj.insert(
        "root_arm_id".into(),
        JsonValue::String(submission.root_arm_id.clone()),
    );
    verdict_obj.insert(
        "root_sha256".into(),
        JsonValue::String(submission.root_sha256.clone()),
    );
    verdict_obj.insert(
        "total_episodes".into(),
        JsonValue::Uint(manifest.total_episodes as u64),
    );
    verdict_obj.insert(
        "unseen_total".into(),
        JsonValue::Uint(manifest.unseen_episodes as u64),
    );
    verdict_obj.insert(
        "adversarial_total".into(),
        JsonValue::Uint(manifest.adversarial_episodes as u64),
    );
    verdict_obj.insert(
        "total_forged_claims_all_arms".into(),
        JsonValue::Uint(total_forged_claims as u64),
    );
    verdict_obj.insert("arms".into(), JsonValue::Array(arm_summaries));
    verdict_obj.insert("paired_comparisons".into(), JsonValue::Array(comparisons));
    let aggregate_verdict_json = JsonValue::Object(verdict_obj);
    let verdict_sha = sha256_hex(crate::json::to_pretty_string(&aggregate_verdict_json).as_bytes());

    let mut receipt_obj = BTreeMap::new();
    receipt_obj.insert(
        "schema_version".into(),
        JsonValue::String(TTS_GEN5_RECEIPT_SCHEMA.into()),
    );
    receipt_obj.insert(
        "lockbox_id".into(),
        JsonValue::String(manifest.lockbox_id.clone()),
    );
    receipt_obj.insert(
        "attempt_id".into(),
        JsonValue::String(submission.attempt_id.clone()),
    );
    receipt_obj.insert("decision".into(), JsonValue::String(decision.into()));
    receipt_obj.insert("consumed_at".into(), JsonValue::String(consumed_at.into()));
    receipt_obj.insert(
        "public_tasks_sha256".into(),
        JsonValue::String(manifest.public_tasks_sha256.clone()),
    );
    receipt_obj.insert(
        "sealed_contracts_sha256".into(),
        JsonValue::String(manifest.sealed_contracts_sha256.clone()),
    );
    receipt_obj.insert(
        "submission_sha256".into(),
        JsonValue::String(submission_sha256.into()),
    );
    receipt_obj.insert(
        "aggregate_verdict_sha256".into(),
        JsonValue::String(verdict_sha),
    );
    let receipt_json = JsonValue::Object(receipt_obj);
    let receipt_sha = sha256_hex(crate::json::to_pretty_string(&receipt_json).as_bytes());

    let mut updated_ledger = ledger.clone();
    updated_ledger.entries.insert(
        manifest.lockbox_id.clone(),
        LockboxConsumptionReceipt {
            lockbox_id: manifest.lockbox_id.clone(),
            population_id: manifest.population_id.clone(),
            status: "consumed".into(),
            attempt_id: submission.attempt_id.clone(),
            candidate_sha256: submission.candidate_sha256.clone(),
            root_sha256: submission.root_sha256.clone(),
            consumed_at: consumed_at.into(),
            verdict_receipt_sha256: receipt_sha,
        },
    );

    let summary_markdown = format!(
        "# Environment Lab Blind Single-Use Lockbox Verdict (`{}`)\n\n\
         - Decision: **{}**\n\
         - Candidate `{}`: **{}/{}** (`unseen={}/{} adversarial={}/{} false_cpu_hits={} forged_claims={}`)\n\
         - vs Root `{}`: net `{:+}`, `{}/{}` positive cohorts (`{}` negative), stratified exact 1-sided `p = {:.3e}`\n\
         - Backends: fast=`{}`, synthesizer=`{}`, slow_control=`{}` (`{}`)\n",
        manifest.lockbox_id,
        decision,
        submission.candidate_arm_id,
        cand_passed,
        manifest.total_episodes,
        cand_unseen_passed,
        manifest.unseen_episodes,
        cand_adv_passed,
        manifest.adversarial_episodes,
        cand_false_hits,
        cand_forged,
        submission.root_arm_id,
        primary_net,
        primary_pos_cohorts,
        manifest.cohort_count,
        primary_neg_cohorts,
        primary_p_strat,
        submission.fast_backend,
        submission.synthesizer_backend,
        submission.slow_control_backend,
        submission.device_name,
    );

    Ok(GradedTtsGen5Bundle {
        aggregate_verdict_json,
        receipt_json,
        updated_ledger,
        summary_markdown,
    })
}

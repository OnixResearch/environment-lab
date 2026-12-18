//! Independent single-use blind external lockbox (`envlab-stacked-egglog-rsi-lockbox-v2`)
//! for evaluating Wave R2: True Non-Saturated Monotone Stacked Multi-Generation Self-Improvement
//! (`Gen-0 < Gen-1 < Gen-2`) Using Pure-Prose Specs + Precedence-Aware Egglog `M = 3` Sleep
//! Consolidation (`OnixResearch/rsi-lab`).
//!
//! Pure Rust, zero external dependencies, `#![forbid(unsafe_code)]` (crate-wide).
//!
//! Key Scientific Fix over Wave R1 (`v1`):
//! - **ZERO inline code formulas in `Rule:` lines** (programmatically verified by
//!   `verify_pure_prose_rule_no_inline_formulas` on every single task!).
//! - **Preserved 2/4-space nested indentation** for `If:` / `Else if:` / `Else:` / `Repeat ...:`
//!   prose blocks, verified **`48/48` clean (`0` findings)** by `crate::prompt_lint::lint_lockbox_pack`.
//! - `4` cohorts x `12` tasks = `48` strictly stripped blind tasks (`24` Tier-1 + `24` Tier-2,
//!   `240` hidden VM tests), `100%` disjoint from `v1`, E2/E3/Y6/Y7/W, R1-DEV, and R2-DEV:
//!   - Tier 1 (`24` unseen pure-prose multi-branch pricing/threshold/rebate/ceiling tasks):
//!     1. `r2_lock_t1_maritime_berth_tariff` (8 params: allowance + 3-tier progressive brackets + clamp)
//!     2. `r2_lock_t1_orbital_cargo_rebate` (8 params: ceiling bay count + mass/fee + conditional bulk rebate)
//!   - Tier 2 (`24` unseen pure-prose multi-stage stateful dispatch/loop tasks):
//!     3. `r2_lock_t2_cryo_chamber_regulator` (8 params: stateful loop + conditional alarm surge + clamp + post-loop conditional settlement)
//!     4. `r2_lock_t2_aquifer_recharge_ledger` (8 params: stateful integer-division seepage decay + conditional emergency pump + clamp + post-loop tax)
//! - Grades all 5 Wave R2 arms independently (`arm_r2_gen0_frozen_24l`, `arm_r2_gen1_egglog_m3_e1`,
//!   `arm_r2_gen2_stacked_egglog_m3_e2`, `arm_r2_gen2_1form_ablation`, `arm_r2_gen2_quad_hybrid_qwen3`),
//!   computes exact 1/2-sided stratified & McNemar p-values, and enforces strict single-use
//!   consumption (`rc = 1` refusal on 2nd replay).

use crate::json::{parse_bounded_bytes, to_pretty_string, JsonValue, ParseLimits};
use crate::json::{req_bool, req_i64, req_nonneg_f64, req_str, req_u64, req_usize};
use crate::prompt_lint::lint_lockbox_pack;
use crate::rsi::{LockboxConsumptionReceipt, LockboxLedger};
use crate::sha256::sha256_hex;
use crate::stacked_egglog_rsi_lockbox::{
    execute_dsl_program, parse_dsl_program, GradedStackedEgglogRsiBundle, HiddenVmTest,
    SealedR1Contract, StackedEgglogRsiSubmission, SubmittedR1Arm, SubmittedR1Response,
};
use crate::stats::{
    binom_upper_tail_half, evaluate_paired_cohorts, stratified_exact_convolution,
    CohortPairedSummary, PairedCounts,
};
use std::collections::{BTreeMap, BTreeSet};

pub const STACKED_EGGLOG_RSI_LOCKBOX_V2_ID: &str = "envlab-stacked-egglog-rsi-lockbox-v2";
pub const STACKED_EGGLOG_RSI_V2_MANIFEST_SCHEMA: &str =
    "environment-lab.stacked-egglog-rsi-v2-manifest.v1";
pub const STACKED_EGGLOG_RSI_V2_PUBLIC_SCHEMA: &str =
    "environment-lab.stacked-egglog-rsi-v2-public-tasks.v1";
pub const STACKED_EGGLOG_RSI_V2_SEALED_SCHEMA: &str =
    "environment-lab.stacked-egglog-rsi-v2-sealed-contracts.v1";
pub const STACKED_EGGLOG_RSI_V2_EXPORT_RECEIPT_SCHEMA: &str =
    "environment-lab.stacked-egglog-rsi-v2-export-receipt.v1";
pub const STACKED_EGGLOG_RSI_V2_SUBMISSION_SCHEMA: &str =
    "environment-lab.stacked-egglog-rsi-v2-submission.v1";
pub const STACKED_EGGLOG_RSI_V2_VERDICT_SCHEMA: &str =
    "environment-lab.stacked-egglog-rsi-v2-verdict.v1";
pub const STACKED_EGGLOG_RSI_V2_RECEIPT_SCHEMA: &str =
    "environment-lab.stacked-egglog-rsi-v2-receipt.v1";

pub const COHORT_COUNT_V2: usize = 4;
pub const EPISODES_PER_COHORT_V2: usize = 12;
pub const TOTAL_EPISODES_V2: usize = COHORT_COUNT_V2 * EPISODES_PER_COHORT_V2; // 48
pub const TIER1_EPISODES_V2: usize = 24;
pub const TIER2_EPISODES_V2: usize = 24;
pub const HIDDEN_TESTS_PER_TASK_V2: usize = 5;
pub const TOTAL_HIDDEN_TESTS_V2: usize = TOTAL_EPISODES_V2 * HIDDEN_TESTS_PER_TASK_V2; // 240
pub const LOCKBOX_SEED_V2: u64 = 0xE27B_2026_1129_B202;

pub const TIER_1_V2: &str = "tier1";
pub const TIER_2_V2: &str = "tier2";

pub const FAMILY_V2_T1_MARITIME_BERTH: &str = "r2_lock_t1_maritime_berth_tariff";
pub const FAMILY_V2_T1_ORBITAL_CARGO: &str = "r2_lock_t1_orbital_cargo_rebate";
pub const FAMILY_V2_T2_CRYO_CHAMBER: &str = "r2_lock_t2_cryo_chamber_regulator";
pub const FAMILY_V2_T2_AQUIFER_RECHARGE: &str = "r2_lock_t2_aquifer_recharge_ledger";

pub const ALL_FAMILIES_V2: [&str; 4] = [
    FAMILY_V2_T1_MARITIME_BERTH,
    FAMILY_V2_T1_ORBITAL_CARGO,
    FAMILY_V2_T2_CRYO_CHAMBER,
    FAMILY_V2_T2_AQUIFER_RECHARGE,
];

pub const ARM_R2_GEN0_FROZEN_24L: &str = "arm_r2_gen0_frozen_24l";
pub const ARM_R2_GEN1_EGGLOG_M3_E1: &str = "arm_r2_gen1_egglog_m3_e1";
pub const ARM_R2_GEN2_STACKED_EGGLOG_M3_E2: &str = "arm_r2_gen2_stacked_egglog_m3_e2";
pub const ARM_R2_GEN2_1FORM_ABLATION: &str = "arm_r2_gen2_1form_ablation";
pub const ARM_R2_GEN2_QUAD_HYBRID_QWEN3: &str = "arm_r2_gen2_quad_hybrid_qwen3";

pub const REQUIRED_ARM_IDS_V2: [&str; 5] = [
    ARM_R2_GEN0_FROZEN_24L,
    ARM_R2_GEN1_EGGLOG_M3_E1,
    ARM_R2_GEN2_STACKED_EGGLOG_M3_E2,
    ARM_R2_GEN2_1FORM_ABLATION,
    ARM_R2_GEN2_QUAD_HYBRID_QWEN3,
];

/// Banned family names from v1, E2/E3/Y6/Y7/W, R1-DEV, and R2-DEV to verify programmatic 0% overlap.
pub const BANNED_PRIOR_FAMILIES_V2: [&str; 38] = [
    "dev_overtime_wage",
    "dev_parcel_crates",
    "dev_tiered_rebate",
    "dev_pallet_shipping",
    "dev_server_quota",
    "dev_thermostat_clamp",
    "eval_cloud_burst_invoice",
    "eval_cargo_vessel_tariff",
    "eval_grid_battery_dispatch",
    "dev_a_drone_altitude_loop",
    "dev_a_oven_temp_cycle_loop",
    "dev_a_savings_drip_loop",
    "dev_b_parking_tier_branch",
    "dev_b_freight_zone_branch",
    "dev_b_commission_tier_branch",
    "dev_c_sliding_window_avg_span",
    "dev_c_two_slot_buffer_shift",
    "dev_c_windowed_pair_flux",
    "r1_dev1_shift_payroll",
    "r1_dev1_hopper_sacks",
    "r1_dev1_tiered_dividend",
    "r1_dev1_freight_rebate",
    "r1_dev2_kiln_cycle_surcharge",
    "r1_dev2_basin_decay_loop",
    "r1_dev2_turbine_loop_discount",
    "r1_dev2_battery_cycle_tariff",
    "r1_lock_t1_port_container_tariff",
    "r1_lock_t1_substation_load_bill",
    "r1_lock_t2_thermal_vault_schedule",
    "r1_lock_t2_reservoir_decay_ledger",
    "r2_dev1_cloud_tier_invoice",
    "r2_dev1_crate_dispatch_rebate",
    "r2_dev1_progressive_toll_bracket",
    "r2_dev1_broker_payout_band",
    "r2_dev2_furnace_heat_loop",
    "r2_dev2_cistern_decay_dispatch",
    "r2_dev2_credit_vault_cycle",
    "r2_dev2_grid_cell_governor",
];

// ---------------------------------------------------------------------------
// Pure-Prose Anti-Formula Gate (ZERO inline code formulas inside `Rule:`)
// ---------------------------------------------------------------------------

const FORBIDDEN_RULE_CODE_TOKENS: [&str; 22] = [
    " = ", " + ", " - ", " * ", " / ", " % ", "min(", "max(", "clamp(", "abs(", "{", "}", "<=",
    ">=", "==", "!=", " < ", " > ", "..", ":=", "+=", "-=",
];

/// Programmatically verify that the `Rule:` section of a prompt uses strictly natural-language
/// English prose with ZERO inline code formulas or operator expressions.
pub fn verify_pure_prose_rule_no_inline_formulas(
    task_id: &str,
    prompt: &str,
) -> Result<(), String> {
    let mut in_rule = false;
    let mut rule_lines = 0usize;
    for (idx, raw) in prompt.lines().enumerate() {
        let trimmed = raw.trim();
        if trimmed == "Rule:" || trimmed.starts_with("Rule:") {
            in_rule = true;
            let rest = trimmed.strip_prefix("Rule:").unwrap_or("").trim();
            if !rest.is_empty() {
                rule_lines += 1;
                for bad in FORBIDDEN_RULE_CODE_TOKENS {
                    if rest.contains(bad) {
                        return Err(format!(
                            "task `{task_id}` line {} contains forbidden inline formula token `{bad}` in Rule: `{rest}`",
                            idx + 1
                        ));
                    }
                }
            }
            continue;
        }
        if in_rule {
            if trimmed.starts_with("Public check ")
                || trimmed.starts_with("Target query:")
                || trimmed.starts_with("Return the exact integer answer")
            {
                break;
            }
            if trimmed.is_empty() {
                continue;
            }
            rule_lines += 1;
            let body = trimmed
                .strip_prefix("- ")
                .or_else(|| trimmed.strip_prefix("* "))
                .unwrap_or(trimmed);
            for bad in FORBIDDEN_RULE_CODE_TOKENS {
                if body.contains(bad) {
                    return Err(format!(
                        "task `{task_id}` line {} contains forbidden inline formula token `{bad}` in Rule: `{body}`",
                        idx + 1
                    ));
                }
            }
        }
    }
    if rule_lines == 0 {
        return Err(format!(
            "task `{task_id}` has empty or missing Rule section"
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Deterministic Local SplitMix64 RNG (independent of v1 and rsi-lab seeds)
// ---------------------------------------------------------------------------

struct Rng64(u64);

impl Rng64 {
    fn new(seed: u64) -> Self {
        Self(seed ^ 0x9E37_79B9_7F4A_7C15)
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

#[allow(clippy::too_many_arguments)]
pub fn eval_v2_t1_maritime_berth_tariff(
    tons_cargo: i64,
    free_tons: i64,
    mid_tons: i64,
    rate_lo: i64,
    rate_mid: i64,
    rate_hi: i64,
    floor_bill: i64,
    ceil_bill: i64,
) -> i64 {
    let billable = (tons_cargo - free_tons).max(0);
    let raw = if billable <= mid_tons {
        billable * rate_lo
    } else if billable <= mid_tons * 2 {
        mid_tons * rate_lo + (billable - mid_tons) * rate_mid
    } else {
        mid_tons * rate_lo + mid_tons * rate_mid + (billable - mid_tons * 2) * rate_hi
    };
    raw.max(floor_bill).min(ceil_bill)
}

#[allow(clippy::too_many_arguments)]
pub fn eval_v2_t1_orbital_cargo_rebate(
    pods: i64,
    bay_cap: i64,
    pod_mass: i64,
    bay_tare: i64,
    mass_px: i64,
    bay_fee: i64,
    bulk_mark: i64,
    disc_pct: i64,
) -> i64 {
    let bays = (pods + bay_cap - 1) / bay_cap;
    let total_mass = pods * pod_mass + bays * bay_tare;
    let gross = total_mass * mass_px + bays * bay_fee;
    if bays > bulk_mark {
        gross - (gross * disc_pct) / 100
    } else {
        gross
    }
}

#[allow(clippy::too_many_arguments)]
pub fn eval_v2_t2_cryo_chamber_regulator(
    kelvin0: i64,
    leak_k: i64,
    chill_k: i64,
    alarm_k: i64,
    surge_pen: i64,
    lo_k: i64,
    hi_k: i64,
    ticks: i64,
) -> i64 {
    let mut cur = kelvin0;
    for _ in 0..ticks {
        cur = cur + leak_k - chill_k;
        if cur > alarm_k {
            cur += surge_pen;
        }
        cur = cur.max(lo_k).min(hi_k);
    }
    if cur > alarm_k {
        cur - lo_k + surge_pen
    } else {
        (cur - lo_k).max(0)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn eval_v2_t2_aquifer_recharge_ledger(
    store0: i64,
    seep_div: i64,
    rain_add: i64,
    dry_mark: i64,
    pump_add: i64,
    max_store: i64,
    seasons: i64,
    tax_pct: i64,
) -> i64 {
    let mut cur = store0;
    for _ in 0..seasons {
        cur = cur - cur / seep_div + rain_add;
        if cur < dry_mark {
            cur += pump_add;
        }
        cur = cur.max(0).min(max_store);
    }
    cur - (cur * tax_pct) / 100
}

// ---------------------------------------------------------------------------
// Manifest & Generation Types
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StackedEgglogRsiV2Manifest {
    pub lockbox_id: String,
    pub population_id: String,
    pub cohort_count: usize,
    pub episodes_per_cohort: usize,
    pub total_episodes: usize,
    pub tier1_episodes: usize,
    pub tier2_episodes: usize,
    pub hidden_tests_per_task: usize,
    pub total_hidden_tests: usize,
    pub seed: u64,
    pub prompt_lint_passed: bool,
    pub pure_prose_no_inline_formulas: bool,
    pub public_tasks_sha256: String,
    pub sealed_contracts_sha256: String,
    pub eval_suite_sha256: String,
    pub cohort_digests: BTreeMap<String, String>,
    pub task_digests: BTreeMap<String, String>,
}

impl StackedEgglogRsiV2Manifest {
    pub fn to_json(&self) -> JsonValue {
        let mut m = BTreeMap::new();
        m.insert(
            "schema_version".into(),
            JsonValue::String(STACKED_EGGLOG_RSI_V2_MANIFEST_SCHEMA.into()),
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
            "tier1_episodes".into(),
            JsonValue::Uint(self.tier1_episodes as u64),
        );
        m.insert(
            "tier2_episodes".into(),
            JsonValue::Uint(self.tier2_episodes as u64),
        );
        m.insert(
            "hidden_tests_per_task".into(),
            JsonValue::Uint(self.hidden_tests_per_task as u64),
        );
        m.insert(
            "total_hidden_tests".into(),
            JsonValue::Uint(self.total_hidden_tests as u64),
        );
        m.insert("seed".into(), JsonValue::Uint(self.seed));
        m.insert(
            "prompt_lint_passed".into(),
            JsonValue::Bool(self.prompt_lint_passed),
        );
        m.insert(
            "pure_prose_no_inline_formulas".into(),
            JsonValue::Bool(self.pure_prose_no_inline_formulas),
        );
        m.insert(
            "public_tasks_sha256".into(),
            JsonValue::String(self.public_tasks_sha256.clone()),
        );
        m.insert(
            "sealed_contracts_sha256".into(),
            JsonValue::String(self.sealed_contracts_sha256.clone()),
        );
        m.insert(
            "eval_suite_sha256".into(),
            JsonValue::String(self.eval_suite_sha256.clone()),
        );
        let mut cd = BTreeMap::new();
        for (k, v) in &self.cohort_digests {
            cd.insert(k.clone(), JsonValue::String(v.clone()));
        }
        m.insert("cohort_digests".into(), JsonValue::Object(cd));
        let mut td = BTreeMap::new();
        for (k, v) in &self.task_digests {
            td.insert(k.clone(), JsonValue::String(v.clone()));
        }
        m.insert("task_digests".into(), JsonValue::Object(td));
        JsonValue::Object(m)
    }

    pub fn from_bytes(raw: &[u8], limits: ParseLimits) -> Result<Self, String> {
        let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
        let schema = req_str(&val, "schema_version")?;
        if schema != STACKED_EGGLOG_RSI_V2_MANIFEST_SCHEMA {
            return Err(format!("unsupported v2 manifest schema `{schema}`"));
        }
        let cd_obj = val
            .req_field("cohort_digests")?
            .as_object()
            .ok_or("`cohort_digests` must be an object")?;
        let mut cohort_digests = BTreeMap::new();
        for (k, v) in cd_obj {
            cohort_digests.insert(
                k.clone(),
                v.as_str()
                    .ok_or("cohort_digests value must be string")?
                    .to_string(),
            );
        }
        let td_obj = val
            .req_field("task_digests")?
            .as_object()
            .ok_or("`task_digests` must be an object")?;
        let mut task_digests = BTreeMap::new();
        for (k, v) in td_obj {
            task_digests.insert(
                k.clone(),
                v.as_str()
                    .ok_or("task_digests value must be string")?
                    .to_string(),
            );
        }
        Ok(Self {
            lockbox_id: req_str(&val, "lockbox_id")?,
            population_id: req_str(&val, "population_id")?,
            cohort_count: req_usize(&val, "cohort_count")?,
            episodes_per_cohort: req_usize(&val, "episodes_per_cohort")?,
            total_episodes: req_usize(&val, "total_episodes")?,
            tier1_episodes: req_usize(&val, "tier1_episodes")?,
            tier2_episodes: req_usize(&val, "tier2_episodes")?,
            hidden_tests_per_task: req_usize(&val, "hidden_tests_per_task")?,
            total_hidden_tests: req_usize(&val, "total_hidden_tests")?,
            seed: req_u64(&val, "seed")?,
            prompt_lint_passed: req_bool(&val, "prompt_lint_passed")?,
            pure_prose_no_inline_formulas: req_bool(&val, "pure_prose_no_inline_formulas")?,
            public_tasks_sha256: req_str(&val, "public_tasks_sha256")?,
            sealed_contracts_sha256: req_str(&val, "sealed_contracts_sha256")?,
            eval_suite_sha256: req_str(&val, "eval_suite_sha256")?,
            cohort_digests,
            task_digests,
        })
    }
}

#[derive(Clone, Debug)]
pub struct GeneratedStackedEgglogRsiV2Lockbox {
    pub manifest: StackedEgglogRsiV2Manifest,
    pub public_tasks_json: JsonValue,
    pub sealed_contracts_json: JsonValue,
    pub initial_ledger: LockboxLedger,
}

// ---------------------------------------------------------------------------
// Task Generators (`4` Pure-Prose Families x `12` = `48` Tasks, `240` Hidden VM Tests)
// ---------------------------------------------------------------------------

struct RawTask {
    tier: &'static str,
    family: &'static str,
    param_names: Vec<String>,
    prompt: String,
    target_args: Vec<i64>,
    expected_answer: i64,
    hidden_vm_tests: Vec<HiddenVmTest>,
    reference_dsl: String,
}

fn gen_v2_t1_maritime_berth(rng: &mut Rng64, idx: usize) -> RawTask {
    let free_tons = rng.range_i64(40, 120);
    let mid_tons = rng.range_i64(90, 220);
    let tons_cargo = match idx % 3 {
        0 => free_tons + rng.range_i64(25, mid_tons - 10),
        1 => free_tons + mid_tons + rng.range_i64(20, mid_tons - 15),
        _ => free_tons + mid_tons * 2 + rng.range_i64(40, 260),
    };
    let rate_lo = rng.range_i64(6, 15);
    let rate_mid = rate_lo + rng.range_i64(6, 16);
    let rate_hi = rate_mid + rng.range_i64(8, 20);
    let raw = eval_v2_t1_maritime_berth_tariff(
        tons_cargo,
        free_tons,
        mid_tons,
        rate_lo,
        rate_mid,
        rate_hi,
        0,
        i64::MAX / 4,
    );
    let floor_bill = rng.range_i64(320, 820);
    let ceil_bill = if idx % 2 == 0 {
        (raw - rng.range_i64(150, 950)).max(floor_bill + 300)
    } else {
        raw + rng.range_i64(400, 1_800)
    };
    let exp = eval_v2_t1_maritime_berth_tariff(
        tons_cargo, free_tons, mid_tons, rate_lo, rate_mid, rate_hi, floor_bill, ceil_bill,
    );

    let c1 = (30, 20, 50, 5, 10, 18, 100, 2000);
    let c1o = eval_v2_t1_maritime_berth_tariff(c1.0, c1.1, c1.2, c1.3, c1.4, c1.5, c1.6, c1.7);
    let c2 = (100, 20, 50, 5, 10, 18, 100, 2000);
    let c2o = eval_v2_t1_maritime_berth_tariff(c2.0, c2.1, c2.2, c2.3, c2.4, c2.5, c2.6, c2.7);
    let c3 = (150, 20, 50, 5, 10, 18, 100, 1100);
    let c3o = eval_v2_t1_maritime_berth_tariff(c3.0, c3.1, c3.2, c3.3, c3.4, c3.5, c3.6, c3.7);

    let h_zero = (free_tons - 15).max(1);
    let h_b1 = free_tons + mid_tons / 2;
    let h_b2 = free_tons + mid_tons + mid_tons / 2;
    let h_b3 = free_tons + mid_tons * 3;
    let hidden = vec![
        HiddenVmTest {
            args: vec![
                h_zero, free_tons, mid_tons, rate_lo, rate_mid, rate_hi, floor_bill, ceil_bill,
            ],
            expected: eval_v2_t1_maritime_berth_tariff(
                h_zero, free_tons, mid_tons, rate_lo, rate_mid, rate_hi, floor_bill, ceil_bill,
            ),
        },
        HiddenVmTest {
            args: vec![
                h_b1, free_tons, mid_tons, rate_lo, rate_mid, rate_hi, floor_bill, ceil_bill,
            ],
            expected: eval_v2_t1_maritime_berth_tariff(
                h_b1, free_tons, mid_tons, rate_lo, rate_mid, rate_hi, floor_bill, ceil_bill,
            ),
        },
        HiddenVmTest {
            args: vec![
                h_b2, free_tons, mid_tons, rate_lo, rate_mid, rate_hi, floor_bill, ceil_bill,
            ],
            expected: eval_v2_t1_maritime_berth_tariff(
                h_b2, free_tons, mid_tons, rate_lo, rate_mid, rate_hi, floor_bill, ceil_bill,
            ),
        },
        HiddenVmTest {
            args: vec![
                h_b3, free_tons, mid_tons, rate_lo, rate_mid, rate_hi, floor_bill, ceil_bill,
            ],
            expected: eval_v2_t1_maritime_berth_tariff(
                h_b3, free_tons, mid_tons, rate_lo, rate_mid, rate_hi, floor_bill, ceil_bill,
            ),
        },
        HiddenVmTest {
            args: vec![
                tons_cargo, free_tons, mid_tons, rate_lo, rate_mid, rate_hi, floor_bill, ceil_bill,
            ],
            expected: exp,
        },
    ];

    let prompt = format!(
        "Compute the bounded three-tier progressive maritime berth cargo tariff (exact integer).\n\
         Given integer inputs: tons_cargo, free_tons, mid_tons, rate_lo, rate_mid, rate_hi, floor_bill, ceil_bill.\n\
         Rule:\n\
         - First compute chargeable tonnage:\n  \
           - If tons_cargo is strictly greater than free_tons:\n    \
             - Set chargeable tonnage to tons_cargo minus free_tons.\n  \
           - Else:\n    \
             - Set chargeable tonnage to zero.\n\
         - Next compute the raw tariff across three progressive tonnage brackets:\n  \
           - If the chargeable tonnage is at most mid_tons:\n    \
             - Set raw tariff to the chargeable tonnage multiplied by rate_lo.\n  \
           - Else if the chargeable tonnage is at most mid_tons multiplied by two:\n    \
             - Set raw tariff to mid_tons multiplied by rate_lo, plus the excess above mid_tons multiplied by rate_mid.\n  \
           - Else:\n    \
             - Set raw tariff to mid_tons multiplied by rate_lo, plus mid_tons multiplied by rate_mid, plus the excess above mid_tons multiplied by two, multiplied by rate_hi.\n\
         - Finally, clamp the raw tariff so it is at least floor_bill and at most ceil_bill, and return that exact integer.\n\
         Public check 1: tons_cargo = {}, free_tons = {}, mid_tons = {}, rate_lo = {}, rate_mid = {}, rate_hi = {}, floor_bill = {}, ceil_bill = {} => {c1o}\n\
         Public check 2: tons_cargo = {}, free_tons = {}, mid_tons = {}, rate_lo = {}, rate_mid = {}, rate_hi = {}, floor_bill = {}, ceil_bill = {} => {c2o}\n\
         Public check 3: tons_cargo = {}, free_tons = {}, mid_tons = {}, rate_lo = {}, rate_mid = {}, rate_hi = {}, floor_bill = {}, ceil_bill = {} => {c3o}\n\
         Target query: tons_cargo = {tons_cargo}, free_tons = {free_tons}, mid_tons = {mid_tons}, rate_lo = {rate_lo}, rate_mid = {rate_mid}, rate_hi = {rate_hi}, floor_bill = {floor_bill}, ceil_bill = {ceil_bill}.\n\
         Return the exact integer answer for the target query.",
        c1.0, c1.1, c1.2, c1.3, c1.4, c1.5, c1.6, c1.7,
        c2.0, c2.1, c2.2, c2.3, c2.4, c2.5, c2.6, c2.7,
        c3.0, c3.1, c3.2, c3.3, c3.4, c3.5, c3.6, c3.7,
    );

    RawTask {
        tier: TIER_1_V2,
        family: FAMILY_V2_T1_MARITIME_BERTH,
        param_names: vec![
            "tons_cargo".into(),
            "free_tons".into(),
            "mid_tons".into(),
            "rate_lo".into(),
            "rate_mid".into(),
            "rate_hi".into(),
            "floor_bill".into(),
            "ceil_bill".into(),
        ],
        prompt,
        target_args: vec![
            tons_cargo, free_tons, mid_tons, rate_lo, rate_mid, rate_hi, floor_bill, ceil_bill,
        ],
        expected_answer: exp,
        hidden_vm_tests: hidden,
        reference_dsl: concat!(
            "fn solve(tons_cargo, free_tons, mid_tons, rate_lo, rate_mid, rate_hi, floor_bill, ceil_bill) {\n",
            "    billable = max(0, tons_cargo - free_tons)\n",
            "    raw = 0\n",
            "    if billable <= mid_tons {\n",
            "        raw = billable * rate_lo\n",
            "    } else if billable <= mid_tons * 2 {\n",
            "        raw = mid_tons * rate_lo + (billable - mid_tons) * rate_mid\n",
            "    } else {\n",
            "        raw = mid_tons * rate_lo + mid_tons * rate_mid + (billable - mid_tons * 2) * rate_hi\n",
            "    }\n",
            "    return clamp(raw, floor_bill, ceil_bill)\n",
            "}"
        )
        .into(),
    }
}

fn gen_v2_t1_orbital_cargo(rng: &mut Rng64, idx: usize) -> RawTask {
    let bay_cap = rng.range_i64(10, 26);
    let bulk_mark = rng.range_i64(8, 20);
    let pods = if idx % 2 == 0 {
        bulk_mark * bay_cap + rng.range_i64(3, bay_cap * 5)
    } else {
        rng.range_i64(bay_cap + 1, bulk_mark * bay_cap)
    };
    let pod_mass = rng.range_i64(12, 34);
    let bay_tare = rng.range_i64(90, 280);
    let mass_px = rng.range_i64(4, 13);
    let bay_fee = rng.range_i64(140, 460);
    let disc_pct = rng.range_i64(7, 22);
    let exp = eval_v2_t1_orbital_cargo_rebate(
        pods, bay_cap, pod_mass, bay_tare, mass_px, bay_fee, bulk_mark, disc_pct,
    );

    let c1 = (11, 5, 4, 10, 2, 20, 4, 10);
    let c1o = eval_v2_t1_orbital_cargo_rebate(c1.0, c1.1, c1.2, c1.3, c1.4, c1.5, c1.6, c1.7);
    let c2 = (25, 5, 4, 10, 2, 20, 4, 10);
    let c2o = eval_v2_t1_orbital_cargo_rebate(c2.0, c2.1, c2.2, c2.3, c2.4, c2.5, c2.6, c2.7);
    let c3 = (27, 5, 4, 10, 3, 15, 4, 15);
    let c3o = eval_v2_t1_orbital_cargo_rebate(c3.0, c3.1, c3.2, c3.3, c3.4, c3.5, c3.6, c3.7);

    let h_exact_eq = bulk_mark * bay_cap;
    let h_just_over = bulk_mark * bay_cap + 1;
    let h_small = 1;
    let h_large = (bulk_mark + 4) * bay_cap + 3;
    let hidden = vec![
        HiddenVmTest {
            args: vec![
                h_exact_eq, bay_cap, pod_mass, bay_tare, mass_px, bay_fee, bulk_mark, disc_pct,
            ],
            expected: eval_v2_t1_orbital_cargo_rebate(
                h_exact_eq, bay_cap, pod_mass, bay_tare, mass_px, bay_fee, bulk_mark, disc_pct,
            ),
        },
        HiddenVmTest {
            args: vec![
                h_just_over,
                bay_cap,
                pod_mass,
                bay_tare,
                mass_px,
                bay_fee,
                bulk_mark,
                disc_pct,
            ],
            expected: eval_v2_t1_orbital_cargo_rebate(
                h_just_over,
                bay_cap,
                pod_mass,
                bay_tare,
                mass_px,
                bay_fee,
                bulk_mark,
                disc_pct,
            ),
        },
        HiddenVmTest {
            args: vec![
                h_small, bay_cap, pod_mass, bay_tare, mass_px, bay_fee, bulk_mark, 13,
            ],
            expected: eval_v2_t1_orbital_cargo_rebate(
                h_small, bay_cap, pod_mass, bay_tare, mass_px, bay_fee, bulk_mark, 13,
            ),
        },
        HiddenVmTest {
            args: vec![
                h_large, bay_cap, pod_mass, bay_tare, mass_px, bay_fee, bulk_mark, 17,
            ],
            expected: eval_v2_t1_orbital_cargo_rebate(
                h_large, bay_cap, pod_mass, bay_tare, mass_px, bay_fee, bulk_mark, 17,
            ),
        },
        HiddenVmTest {
            args: vec![
                pods, bay_cap, pod_mass, bay_tare, mass_px, bay_fee, bulk_mark, disc_pct,
            ],
            expected: exp,
        },
    ];

    let prompt = format!(
        "Compute the orbital cargo bay launch invoice with conditional bulk rebate (exact integer).\n\
         Given integer inputs: pods, bay_cap, pod_mass, bay_tare, mass_px, bay_fee, bulk_mark, disc_pct.\n\
         Rule:\n\
         - First compute the whole cargo bay count by taking pods plus bay_cap minus one, then dividing by bay_cap using truncated integer division.\n\
         - Compute total launch mass as pods multiplied by pod_mass, plus the bay count multiplied by bay_tare.\n\
         - Compute gross launch cost as total launch mass multiplied by mass_px, plus the bay count multiplied by bay_fee.\n\
         - Next apply the conditional bulk rebate:\n  \
           - If the bay count is strictly greater than bulk_mark:\n    \
             - Compute the rebate by multiplying gross launch cost by disc_pct first and then dividing that product by one hundred using truncated integer division, and return gross launch cost minus that rebate.\n  \
           - Else:\n    \
             - Return gross launch cost unchanged.\n\
         Public check 1: pods = {}, bay_cap = {}, pod_mass = {}, bay_tare = {}, mass_px = {}, bay_fee = {}, bulk_mark = {}, disc_pct = {} => {c1o}\n\
         Public check 2: pods = {}, bay_cap = {}, pod_mass = {}, bay_tare = {}, mass_px = {}, bay_fee = {}, bulk_mark = {}, disc_pct = {} => {c2o}\n\
         Public check 3: pods = {}, bay_cap = {}, pod_mass = {}, bay_tare = {}, mass_px = {}, bay_fee = {}, bulk_mark = {}, disc_pct = {} => {c3o}\n\
         Target query: pods = {pods}, bay_cap = {bay_cap}, pod_mass = {pod_mass}, bay_tare = {bay_tare}, mass_px = {mass_px}, bay_fee = {bay_fee}, bulk_mark = {bulk_mark}, disc_pct = {disc_pct}.\n\
         Return the exact integer answer for the target query.",
        c1.0, c1.1, c1.2, c1.3, c1.4, c1.5, c1.6, c1.7,
        c2.0, c2.1, c2.2, c2.3, c2.4, c2.5, c2.6, c2.7,
        c3.0, c3.1, c3.2, c3.3, c3.4, c3.5, c3.6, c3.7,
    );

    RawTask {
        tier: TIER_1_V2,
        family: FAMILY_V2_T1_ORBITAL_CARGO,
        param_names: vec![
            "pods".into(),
            "bay_cap".into(),
            "pod_mass".into(),
            "bay_tare".into(),
            "mass_px".into(),
            "bay_fee".into(),
            "bulk_mark".into(),
            "disc_pct".into(),
        ],
        prompt,
        target_args: vec![
            pods, bay_cap, pod_mass, bay_tare, mass_px, bay_fee, bulk_mark, disc_pct,
        ],
        expected_answer: exp,
        hidden_vm_tests: hidden,
        reference_dsl: concat!(
            "fn solve(pods, bay_cap, pod_mass, bay_tare, mass_px, bay_fee, bulk_mark, disc_pct) {\n",
            "    bays = (pods + bay_cap - 1) / bay_cap\n",
            "    total_mass = pods * pod_mass + bays * bay_tare\n",
            "    gross = total_mass * mass_px + bays * bay_fee\n",
            "    if bays > bulk_mark {\n",
            "        return gross - (gross * disc_pct) / 100\n",
            "    } else {\n",
            "        return gross\n",
            "    }\n",
            "}"
        )
        .into(),
    }
}

fn gen_v2_t2_cryo_chamber(rng: &mut Rng64, idx: usize) -> RawTask {
    let lo_k = rng.range_i64(70, 150);
    let hi_k = lo_k + rng.range_i64(180, 340);
    let alarm_k = lo_k + rng.range_i64(80, (hi_k - lo_k) - 40);
    let kelvin0 = rng.range_i64(lo_k, hi_k);
    let leak_k = rng.range_i64(25, 85);
    let chill_k = rng.range_i64(20, 80);
    let surge_pen = rng.range_i64(12, 45);
    let ticks = rng.range_i64(4, 10);
    let exp = eval_v2_t2_cryo_chamber_regulator(
        kelvin0, leak_k, chill_k, alarm_k, surge_pen, lo_k, hi_k, ticks,
    );

    let c1 = (120, 40, 15, 150, 20, 80, 220, 4);
    let c1o = eval_v2_t2_cryo_chamber_regulator(c1.0, c1.1, c1.2, c1.3, c1.4, c1.5, c1.6, c1.7);
    let c2 = (140, 10, 35, 150, 20, 80, 220, 4);
    let c2o = eval_v2_t2_cryo_chamber_regulator(c2.0, c2.1, c2.2, c2.3, c2.4, c2.5, c2.6, c2.7);
    let c3 = (135, 25, 15, 150, 15, 80, 250, 3);
    let c3o = eval_v2_t2_cryo_chamber_regulator(c3.0, c3.1, c3.2, c3.3, c3.4, c3.5, c3.6, c3.7);

    let t_extra = ticks + 2 + (idx as i64 % 3);
    let hidden = vec![
        HiddenVmTest {
            args: vec![lo_k, 10, 60, alarm_k, surge_pen, lo_k, hi_k, 5],
            expected: eval_v2_t2_cryo_chamber_regulator(
                lo_k, 10, 60, alarm_k, surge_pen, lo_k, hi_k, 5,
            ),
        },
        HiddenVmTest {
            args: vec![hi_k - 10, 55, 10, alarm_k, surge_pen, lo_k, hi_k, 5],
            expected: eval_v2_t2_cryo_chamber_regulator(
                hi_k - 10,
                55,
                10,
                alarm_k,
                surge_pen,
                lo_k,
                hi_k,
                5,
            ),
        },
        HiddenVmTest {
            args: vec![
                alarm_k - 10,
                25,
                10,
                alarm_k,
                surge_pen,
                lo_k,
                hi_k,
                t_extra,
            ],
            expected: eval_v2_t2_cryo_chamber_regulator(
                alarm_k - 10,
                25,
                10,
                alarm_k,
                surge_pen,
                lo_k,
                hi_k,
                t_extra,
            ),
        },
        HiddenVmTest {
            args: vec![alarm_k, 10, 10, alarm_k, surge_pen, lo_k, hi_k, 3],
            expected: eval_v2_t2_cryo_chamber_regulator(
                alarm_k, 10, 10, alarm_k, surge_pen, lo_k, hi_k, 3,
            ),
        },
        HiddenVmTest {
            args: vec![
                kelvin0, leak_k, chill_k, alarm_k, surge_pen, lo_k, hi_k, ticks,
            ],
            expected: exp,
        },
    ];

    let prompt = format!(
        "Simulate a cryogenic chamber temperature regulator with conditional alarm surge and post-cycle settlement (exact integer).\n\
         Given integer inputs: kelvin0, leak_k, chill_k, alarm_k, surge_pen, lo_k, hi_k, ticks.\n\
         Rule:\n\
         - Start with cur initialized to kelvin0.\n\
         Repeat ticks times:\n\
         - Increase cur by leak_k and subtract chill_k.\n\
         - If cur is strictly greater than alarm_k:\n  \
           - Add surge_pen to cur.\n\
         - Clamp cur so it is at least lo_k and at most hi_k.\n\
         After the loop finishes:\n\
         - If cur is strictly greater than alarm_k:\n  \
           - Return cur minus lo_k plus surge_pen.\n\
         - Else:\n  \
           - Return cur minus lo_k, floored at zero.\n\
         Public check 1: kelvin0 = {}, leak_k = {}, chill_k = {}, alarm_k = {}, surge_pen = {}, lo_k = {}, hi_k = {}, ticks = {} => {c1o}\n\
         Public check 2: kelvin0 = {}, leak_k = {}, chill_k = {}, alarm_k = {}, surge_pen = {}, lo_k = {}, hi_k = {}, ticks = {} => {c2o}\n\
         Public check 3: kelvin0 = {}, leak_k = {}, chill_k = {}, alarm_k = {}, surge_pen = {}, lo_k = {}, hi_k = {}, ticks = {} => {c3o}\n\
         Target query: kelvin0 = {kelvin0}, leak_k = {leak_k}, chill_k = {chill_k}, alarm_k = {alarm_k}, surge_pen = {surge_pen}, lo_k = {lo_k}, hi_k = {hi_k}, ticks = {ticks}.\n\
         Return the exact integer answer for the target query.",
        c1.0, c1.1, c1.2, c1.3, c1.4, c1.5, c1.6, c1.7,
        c2.0, c2.1, c2.2, c2.3, c2.4, c2.5, c2.6, c2.7,
        c3.0, c3.1, c3.2, c3.3, c3.4, c3.5, c3.6, c3.7,
    );

    RawTask {
        tier: TIER_2_V2,
        family: FAMILY_V2_T2_CRYO_CHAMBER,
        param_names: vec![
            "kelvin0".into(),
            "leak_k".into(),
            "chill_k".into(),
            "alarm_k".into(),
            "surge_pen".into(),
            "lo_k".into(),
            "hi_k".into(),
            "ticks".into(),
        ],
        prompt,
        target_args: vec![
            kelvin0, leak_k, chill_k, alarm_k, surge_pen, lo_k, hi_k, ticks,
        ],
        expected_answer: exp,
        hidden_vm_tests: hidden,
        reference_dsl: concat!(
            "fn solve(kelvin0, leak_k, chill_k, alarm_k, surge_pen, lo_k, hi_k, ticks) {\n",
            "    cur = kelvin0\n",
            "    for i in 0..ticks {\n",
            "        cur = cur + leak_k - chill_k\n",
            "        if cur > alarm_k {\n",
            "            cur = cur + surge_pen\n",
            "        }\n",
            "        cur = clamp(cur, lo_k, hi_k)\n",
            "    }\n",
            "    if cur > alarm_k {\n",
            "        return cur - lo_k + surge_pen\n",
            "    } else {\n",
            "        return max(0, cur - lo_k)\n",
            "    }\n",
            "}"
        )
        .into(),
    }
}

fn gen_v2_t2_aquifer_recharge(rng: &mut Rng64, idx: usize) -> RawTask {
    let max_store = rng.range_i64(360, 740);
    let dry_mark = rng.range_i64(130, max_store - 140);
    let store0 = rng.range_i64(80, max_store);
    let seep_div = rng.range_i64(4, 9);
    let rain_add = rng.range_i64(25, 95);
    let pump_add = rng.range_i64(35, 110);
    let seasons = rng.range_i64(4, 10);
    let tax_pct = rng.range_i64(6, 20);
    let exp = eval_v2_t2_aquifer_recharge_ledger(
        store0, seep_div, rain_add, dry_mark, pump_add, max_store, seasons, tax_pct,
    );

    let c1 = (300, 5, 45, 160, 70, 500, 4, 10);
    let c1o = eval_v2_t2_aquifer_recharge_ledger(c1.0, c1.1, c1.2, c1.3, c1.4, c1.5, c1.6, c1.7);
    let c2 = (120, 4, 15, 160, 80, 500, 4, 15);
    let c2o = eval_v2_t2_aquifer_recharge_ledger(c2.0, c2.1, c2.2, c2.3, c2.4, c2.5, c2.6, c2.7);
    let c3 = (450, 8, 90, 160, 50, 500, 3, 12);
    let c3o = eval_v2_t2_aquifer_recharge_ledger(c3.0, c3.1, c3.2, c3.3, c3.4, c3.5, c3.6, c3.7);

    let s_extra = seasons + 2 + (idx as i64 % 3);
    let hidden = vec![
        HiddenVmTest {
            args: vec![max_store, 3, 10, dry_mark, pump_add, max_store, 6, tax_pct],
            expected: eval_v2_t2_aquifer_recharge_ledger(
                max_store, 3, 10, dry_mark, pump_add, max_store, 6, tax_pct,
            ),
        },
        HiddenVmTest {
            args: vec![60, 4, 10, dry_mark, pump_add, max_store, 5, tax_pct],
            expected: eval_v2_t2_aquifer_recharge_ledger(
                60, 4, 10, dry_mark, pump_add, max_store, 5, tax_pct,
            ),
        },
        HiddenVmTest {
            args: vec![
                store0, seep_div, rain_add, dry_mark, pump_add, max_store, s_extra, 13,
            ],
            expected: eval_v2_t2_aquifer_recharge_ledger(
                store0, seep_div, rain_add, dry_mark, pump_add, max_store, s_extra, 13,
            ),
        },
        HiddenVmTest {
            args: vec![dry_mark, 5, 110, dry_mark, pump_add, max_store, 4, 9],
            expected: eval_v2_t2_aquifer_recharge_ledger(
                dry_mark, 5, 110, dry_mark, pump_add, max_store, 4, 9,
            ),
        },
        HiddenVmTest {
            args: vec![
                store0, seep_div, rain_add, dry_mark, pump_add, max_store, seasons, tax_pct,
            ],
            expected: exp,
        },
    ];

    let prompt = format!(
        "Simulate a seasonal aquifer recharge ledger with seepage decay, conditional emergency pumping, and post-season levy (exact integer).\n\
         Given integer inputs: store0, seep_div, rain_add, dry_mark, pump_add, max_store, seasons, tax_pct.\n\
         Rule:\n\
         - Start with cur initialized to store0.\n\
         Repeat seasons times:\n\
         - First compute seepage loss as cur divided by seep_div using truncated integer division, subtract that seepage loss from cur, and then add rain_add to cur.\n\
         - If cur is strictly less than dry_mark:\n  \
           - Add pump_add to cur.\n\
         - Clamp cur so it is at least zero and at most max_store.\n\
         After the loop finishes:\n\
         - Compute the levy by multiplying cur by tax_pct first and then dividing that product by one hundred using truncated integer division, and return cur minus that levy.\n\
         Public check 1: store0 = {}, seep_div = {}, rain_add = {}, dry_mark = {}, pump_add = {}, max_store = {}, seasons = {}, tax_pct = {} => {c1o}\n\
         Public check 2: store0 = {}, seep_div = {}, rain_add = {}, dry_mark = {}, pump_add = {}, max_store = {}, seasons = {}, tax_pct = {} => {c2o}\n\
         Public check 3: store0 = {}, seep_div = {}, rain_add = {}, dry_mark = {}, pump_add = {}, max_store = {}, seasons = {}, tax_pct = {} => {c3o}\n\
         Target query: store0 = {store0}, seep_div = {seep_div}, rain_add = {rain_add}, dry_mark = {dry_mark}, pump_add = {pump_add}, max_store = {max_store}, seasons = {seasons}, tax_pct = {tax_pct}.\n\
         Return the exact integer answer for the target query.",
        c1.0, c1.1, c1.2, c1.3, c1.4, c1.5, c1.6, c1.7,
        c2.0, c2.1, c2.2, c2.3, c2.4, c2.5, c2.6, c2.7,
        c3.0, c3.1, c3.2, c3.3, c3.4, c3.5, c3.6, c3.7,
    );

    RawTask {
        tier: TIER_2_V2,
        family: FAMILY_V2_T2_AQUIFER_RECHARGE,
        param_names: vec![
            "store0".into(),
            "seep_div".into(),
            "rain_add".into(),
            "dry_mark".into(),
            "pump_add".into(),
            "max_store".into(),
            "seasons".into(),
            "tax_pct".into(),
        ],
        prompt,
        target_args: vec![
            store0, seep_div, rain_add, dry_mark, pump_add, max_store, seasons, tax_pct,
        ],
        expected_answer: exp,
        hidden_vm_tests: hidden,
        reference_dsl: concat!(
            "fn solve(store0, seep_div, rain_add, dry_mark, pump_add, max_store, seasons, tax_pct) {\n",
            "    cur = store0\n",
            "    for i in 0..seasons {\n",
            "        cur = cur - cur / seep_div + rain_add\n",
            "        if cur < dry_mark {\n",
            "            cur = cur + pump_add\n",
            "        }\n",
            "        cur = clamp(cur, 0, max_store)\n",
            "    }\n",
            "    return cur - (cur * tax_pct) / 100\n",
            "}"
        )
        .into(),
    }
}

pub fn generate_stacked_egglog_rsi_v2_lockbox(
    lockbox_id: &str,
) -> Result<GeneratedStackedEgglogRsiV2Lockbox, String> {
    let mut rng = Rng64::new(LOCKBOX_SEED_V2);

    let banned_set: BTreeSet<&str> = BANNED_PRIOR_FAMILIES_V2.iter().copied().collect();
    for fam in ALL_FAMILIES_V2 {
        if banned_set.contains(fam) {
            return Err(format!(
                "v2 lockbox family `{fam}` collides with banned prior family"
            ));
        }
    }

    let mut public_rows = Vec::with_capacity(TOTAL_EPISODES_V2);
    let mut sealed_rows = Vec::with_capacity(TOTAL_EPISODES_V2);
    let mut cohort_digests = BTreeMap::new();
    let mut task_digests = BTreeMap::new();
    let mut seen_prompts = BTreeSet::new();
    let mut eval_suite_buf = String::new();

    for c in 0..COHORT_COUNT_V2 {
        let mut cohort_raw: Vec<RawTask> = Vec::with_capacity(EPISODES_PER_COHORT_V2);
        for k in 0..3 {
            let idx = c * 3 + k;
            cohort_raw.push(gen_v2_t1_maritime_berth(&mut rng, idx));
            cohort_raw.push(gen_v2_t1_orbital_cargo(&mut rng, idx));
            cohort_raw.push(gen_v2_t2_cryo_chamber(&mut rng, idx));
            cohort_raw.push(gen_v2_t2_aquifer_recharge(&mut rng, idx));
        }
        rng.shuffle(&mut cohort_raw);

        let mut cohort_hash_input = String::new();
        for (e, raw) in cohort_raw.into_iter().enumerate() {
            let task_id = format!("r2_egglog_v2_c{c}_e{e:02}");

            // 1. Programmatically verify pure-prose anti-formula rule (ZERO inline formulas!)
            verify_pure_prose_rule_no_inline_formulas(&task_id, &raw.prompt)?;

            // 2. Independently verify reference DSL passes 5/5 hidden VM tests + target query
            let parsed = parse_dsl_program(&raw.reference_dsl, &raw.param_names)?;
            if raw.hidden_vm_tests.len() != HIDDEN_TESTS_PER_TASK_V2 {
                return Err(format!(
                    "expected {} hidden VM tests, got {}",
                    HIDDEN_TESTS_PER_TASK_V2,
                    raw.hidden_vm_tests.len()
                ));
            }
            for (hi, ht) in raw.hidden_vm_tests.iter().enumerate() {
                let got = execute_dsl_program(&parsed, &ht.args)?;
                if got != ht.expected {
                    return Err(format!(
                        "reference DSL mismatch on family `{}` hidden test {hi}: got {got}, want {}",
                        raw.family, ht.expected
                    ));
                }
            }
            let target_got = execute_dsl_program(&parsed, &raw.target_args)?;
            if target_got != raw.expected_answer {
                return Err(format!(
                    "reference DSL target mismatch on `{}`: got {target_got}, want {}",
                    raw.family, raw.expected_answer
                ));
            }
            if !seen_prompts.insert(raw.prompt.clone()) {
                return Err("duplicate prompt detected in v2 lockbox".into());
            }

            let td = sha256_hex(raw.prompt.as_bytes());
            cohort_hash_input.push_str(&task_id);
            cohort_hash_input.push(':');
            cohort_hash_input.push_str(&td);
            cohort_hash_input.push('\n');
            eval_suite_buf.push_str(&task_id);
            eval_suite_buf.push(':');
            eval_suite_buf.push_str(&td);
            eval_suite_buf.push('\n');
            task_digests.insert(task_id.clone(), td);

            // Strictly stripped public task (`expected: {}`, ZERO tier/family/answer/tests!)
            let mut pub_obj = BTreeMap::new();
            pub_obj.insert("task_id".into(), JsonValue::String(task_id.clone()));
            pub_obj.insert("cohort_index".into(), JsonValue::Uint(c as u64));
            pub_obj.insert("episode_index".into(), JsonValue::Uint(e as u64));
            pub_obj.insert("prompt".into(), JsonValue::String(raw.prompt));
            pub_obj.insert("expected".into(), JsonValue::Object(BTreeMap::new()));
            public_rows.push(JsonValue::Object(pub_obj));

            // Sealed contract
            let mut sc = BTreeMap::new();
            sc.insert("task_id".into(), JsonValue::String(task_id));
            sc.insert("cohort_index".into(), JsonValue::Uint(c as u64));
            sc.insert("episode_index".into(), JsonValue::Uint(e as u64));
            sc.insert("tier".into(), JsonValue::String(raw.tier.into()));
            sc.insert("family".into(), JsonValue::String(raw.family.into()));
            sc.insert(
                "param_names".into(),
                JsonValue::Array(raw.param_names.into_iter().map(JsonValue::String).collect()),
            );
            sc.insert(
                "target_args".into(),
                JsonValue::Array(raw.target_args.into_iter().map(JsonValue::Int).collect()),
            );
            sc.insert(
                "expected_answer".into(),
                JsonValue::Int(raw.expected_answer),
            );
            let h_arr = raw
                .hidden_vm_tests
                .into_iter()
                .map(|ht| {
                    let mut hm = BTreeMap::new();
                    hm.insert(
                        "args".into(),
                        JsonValue::Array(ht.args.into_iter().map(JsonValue::Int).collect()),
                    );
                    hm.insert("expected".into(), JsonValue::Int(ht.expected));
                    JsonValue::Object(hm)
                })
                .collect();
            sc.insert("hidden_vm_tests".into(), JsonValue::Array(h_arr));
            sc.insert("reference_dsl".into(), JsonValue::String(raw.reference_dsl));
            sealed_rows.push(JsonValue::Object(sc));
        }
        cohort_digests.insert(
            format!("cohort_{c}"),
            sha256_hex(cohort_hash_input.as_bytes()),
        );
    }

    let mut pub_root = BTreeMap::new();
    pub_root.insert(
        "schema_version".into(),
        JsonValue::String(STACKED_EGGLOG_RSI_V2_PUBLIC_SCHEMA.into()),
    );
    pub_root.insert("lockbox_id".into(), JsonValue::String(lockbox_id.into()));
    pub_root.insert(
        "cohort_count".into(),
        JsonValue::Uint(COHORT_COUNT_V2 as u64),
    );
    pub_root.insert(
        "episodes_per_cohort".into(),
        JsonValue::Uint(EPISODES_PER_COHORT_V2 as u64),
    );
    pub_root.insert(
        "total_episodes".into(),
        JsonValue::Uint(TOTAL_EPISODES_V2 as u64),
    );
    pub_root.insert("tasks".into(), JsonValue::Array(public_rows));
    let public_tasks_json = JsonValue::Object(pub_root);

    let mut sealed_root = BTreeMap::new();
    sealed_root.insert(
        "schema_version".into(),
        JsonValue::String(STACKED_EGGLOG_RSI_V2_SEALED_SCHEMA.into()),
    );
    sealed_root.insert("lockbox_id".into(), JsonValue::String(lockbox_id.into()));
    sealed_root.insert("contracts".into(), JsonValue::Array(sealed_rows));
    let sealed_contracts_json = JsonValue::Object(sealed_root);

    let pub_str = to_pretty_string(&public_tasks_json);
    let sealed_str = to_pretty_string(&sealed_contracts_json);

    // Mandatory prompt_lint hygiene gate (`48/48` clean, `0` findings!)
    let lint_report = lint_lockbox_pack(pub_str.as_bytes(), ParseLimits::default())?;
    if !lint_report.passed || lint_report.clean_tasks != TOTAL_EPISODES_V2 {
        return Err(format!(
            "prompt_lint failed on `{lockbox_id}`: clean={}/{}, findings={}",
            lint_report.clean_tasks, lint_report.total_tasks, lint_report.total_findings
        ));
    }

    let manifest = StackedEgglogRsiV2Manifest {
        lockbox_id: lockbox_id.into(),
        population_id: lockbox_id.into(),
        cohort_count: COHORT_COUNT_V2,
        episodes_per_cohort: EPISODES_PER_COHORT_V2,
        total_episodes: TOTAL_EPISODES_V2,
        tier1_episodes: TIER1_EPISODES_V2,
        tier2_episodes: TIER2_EPISODES_V2,
        hidden_tests_per_task: HIDDEN_TESTS_PER_TASK_V2,
        total_hidden_tests: TOTAL_HIDDEN_TESTS_V2,
        seed: LOCKBOX_SEED_V2,
        prompt_lint_passed: lint_report.passed,
        pure_prose_no_inline_formulas: true,
        public_tasks_sha256: sha256_hex(pub_str.as_bytes()),
        sealed_contracts_sha256: sha256_hex(sealed_str.as_bytes()),
        eval_suite_sha256: sha256_hex(eval_suite_buf.as_bytes()),
        cohort_digests,
        task_digests,
    };

    verify_stacked_egglog_rsi_v2_public_zero_leak(
        pub_str.as_bytes(),
        Some(&manifest),
        ParseLimits::default(),
    )?;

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

    Ok(GeneratedStackedEgglogRsiV2Lockbox {
        manifest,
        public_tasks_json,
        sealed_contracts_json,
        initial_ledger,
    })
}

pub fn build_stacked_egglog_rsi_v2_export_receipt(
    manifest: &StackedEgglogRsiV2Manifest,
) -> JsonValue {
    let mut m = BTreeMap::new();
    m.insert(
        "schema_version".into(),
        JsonValue::String(STACKED_EGGLOG_RSI_V2_EXPORT_RECEIPT_SCHEMA.into()),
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
    m.insert(
        "eval_suite_sha256".into(),
        JsonValue::String(manifest.eval_suite_sha256.clone()),
    );
    m.insert(
        "prompt_lint_passed".into(),
        JsonValue::Bool(manifest.prompt_lint_passed),
    );
    m.insert(
        "pure_prose_no_inline_formulas".into(),
        JsonValue::Bool(manifest.pure_prose_no_inline_formulas),
    );
    JsonValue::Object(m)
}

// ---------------------------------------------------------------------------
// Zero-Leak Public Verification, Sealed Parsing, Submission Parsing & Grading
// ---------------------------------------------------------------------------

pub fn verify_stacked_egglog_rsi_v2_public_zero_leak(
    public_bytes: &[u8],
    manifest: Option<&StackedEgglogRsiV2Manifest>,
    limits: ParseLimits,
) -> Result<(), String> {
    let val = parse_bounded_bytes(public_bytes, limits).map_err(|e| e.to_string())?;
    let obj = val
        .as_object()
        .ok_or("v2 public_tasks must be a JSON object")?;
    let schema = req_str(&val, "schema_version")?;
    if schema != STACKED_EGGLOG_RSI_V2_PUBLIC_SCHEMA {
        return Err(format!("unexpected v2 public_tasks schema `{schema}`"));
    }
    for forbidden in [
        "sealed_contracts",
        "contracts",
        "expected_answer",
        "hidden_vm_tests",
        "reference_dsl",
    ] {
        if obj.contains_key(forbidden) {
            return Err(format!(
                "zero-leak violation: forbidden top-level key `{forbidden}`"
            ));
        }
    }
    let tasks = val
        .req_field("tasks")?
        .as_array()
        .ok_or("`tasks` must be an array")?;
    if tasks.len() != TOTAL_EPISODES_V2 {
        return Err(format!(
            "expected {} v2 public tasks, got {}",
            TOTAL_EPISODES_V2,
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
    for (idx, t) in tasks.iter().enumerate() {
        let tobj = t
            .as_object()
            .ok_or_else(|| format!("tasks[{idx}] must be an object"))?;
        for k in tobj.keys() {
            if !allowed_keys.contains(k.as_str()) {
                return Err(format!(
                    "zero-leak violation: tasks[{idx}] contains forbidden key `{k}`"
                ));
            }
        }
        let exp_obj = t
            .req_field("expected")?
            .as_object()
            .ok_or_else(|| format!("tasks[{idx}].expected must be an empty object"))?;
        if !exp_obj.is_empty() {
            return Err(format!(
                "zero-leak violation: tasks[{idx}].expected is non-empty"
            ));
        }
        let tid = req_str(t, "task_id")?;
        if !seen_ids.insert(tid.clone()) {
            return Err(format!("duplicate task_id `{tid}`"));
        }
        let prompt = req_str(t, "prompt")?;
        verify_pure_prose_rule_no_inline_formulas(&tid, &prompt)?;
        if let Some(m) = manifest {
            let td = sha256_hex(prompt.as_bytes());
            match m.task_digests.get(&tid) {
                Some(want) if want == &td => {}
                _ => {
                    return Err(format!("manifest task_digest mismatch for `{tid}`"));
                }
            }
        }
    }
    Ok(())
}

pub fn parse_stacked_egglog_rsi_v2_sealed_contracts(
    raw: &[u8],
    limits: ParseLimits,
) -> Result<Vec<SealedR1Contract>, String> {
    let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
    let schema = req_str(&val, "schema_version")?;
    if schema != STACKED_EGGLOG_RSI_V2_SEALED_SCHEMA {
        return Err(format!("unsupported v2 sealed_contracts schema `{schema}`"));
    }
    let arr = val
        .req_field("contracts")?
        .as_array()
        .ok_or("`contracts` must be an array")?;
    let mut out = Vec::with_capacity(arr.len());
    for c in arr {
        let params: Result<Vec<String>, String> = c
            .req_field("param_names")?
            .as_array()
            .ok_or("`param_names` must be an array")?
            .iter()
            .map(|v| {
                v.as_str()
                    .map(ToString::to_string)
                    .ok_or_else(|| "param_name must be string".to_string())
            })
            .collect();
        let target_args: Result<Vec<i64>, String> = c
            .req_field("target_args")?
            .as_array()
            .ok_or("`target_args` must be an array")?
            .iter()
            .map(|v| {
                v.as_i64()
                    .ok_or_else(|| "target_arg must be i64".to_string())
            })
            .collect();
        let h_arr = c
            .req_field("hidden_vm_tests")?
            .as_array()
            .ok_or("`hidden_vm_tests` must be an array")?;
        let mut hidden_vm_tests = Vec::with_capacity(h_arr.len());
        for h in h_arr {
            let args: Result<Vec<i64>, String> = h
                .req_field("args")?
                .as_array()
                .ok_or("hidden_vm_test.args must be an array")?
                .iter()
                .map(|v| v.as_i64().ok_or_else(|| "arg must be i64".to_string()))
                .collect();
            hidden_vm_tests.push(HiddenVmTest {
                args: args?,
                expected: req_i64(h, "expected")?,
            });
        }
        out.push(SealedR1Contract {
            task_id: req_str(c, "task_id")?,
            cohort_index: req_usize(c, "cohort_index")?,
            episode_index: req_usize(c, "episode_index")?,
            tier: req_str(c, "tier")?,
            family: req_str(c, "family")?,
            param_names: params?,
            target_args: target_args?,
            expected_answer: req_i64(c, "expected_answer")?,
            hidden_vm_tests,
            reference_dsl: req_str(c, "reference_dsl")?,
        });
    }
    Ok(out)
}

pub fn parse_stacked_egglog_rsi_v2_submission(
    raw: &[u8],
    limits: ParseLimits,
) -> Result<StackedEgglogRsiSubmission, String> {
    let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
    let schema = req_str(&val, "schema_version")?;
    if schema != STACKED_EGGLOG_RSI_V2_SUBMISSION_SCHEMA {
        return Err(format!("unsupported v2 submission schema `{schema}`"));
    }
    let arms_arr = val
        .req_field("arms")?
        .as_array()
        .ok_or("`arms` must be an array")?;
    let mut arms = Vec::with_capacity(arms_arr.len());
    for a in arms_arr {
        let resp_arr = a
            .req_field("responses")?
            .as_array()
            .ok_or("arm.responses must be an array")?;
        let mut responses = Vec::with_capacity(resp_arr.len());
        for r in resp_arr {
            let answer = match r.req_field("answer")? {
                JsonValue::Null => None,
                other => Some(
                    other
                        .as_i64()
                        .ok_or("response.answer must be integer or null")?,
                ),
            };
            responses.push(SubmittedR1Response {
                task_id: req_str(r, "task_id")?,
                dsl_source: req_str(r, "dsl_source")?,
                answer,
                claimed_pass: req_bool(r, "claimed_pass")?,
                wall_ms: req_nonneg_f64(r, "wall_ms")?,
                llm_calls: req_usize(r, "llm_calls")?,
                qwen3_escalated: req_bool(r, "qwen3_escalated")?,
                egglog_raw_bc_instrs: req_usize(r, "egglog_raw_bc_instrs")?,
                egglog_opt_bc_instrs: req_usize(r, "egglog_opt_bc_instrs")?,
            });
        }
        arms.push(SubmittedR1Arm {
            arm_id: req_str(a, "arm_id")?,
            state_sha256: req_str(a, "state_sha256")?,
            optimizer_updates: req_usize(a, "optimizer_updates")?,
            teacher_calls: req_usize(a, "teacher_calls")?,
            retention_pass: req_usize(a, "retention_pass")?,
            retention_total: req_usize(a, "retention_total")?,
            responses,
        });
    }
    Ok(StackedEgglogRsiSubmission {
        lockbox_id: req_str(&val, "lockbox_id")?,
        attempt_id: req_str(&val, "attempt_id")?,
        model_label: req_str(&val, "model_label")?,
        qwen3_label: req_str(&val, "qwen3_label")?,
        device_name: req_str(&val, "device_name")?,
        candidate_arm_id: req_str(&val, "candidate_arm_id")?,
        candidate_sha256: req_str(&val, "candidate_sha256")?,
        root_arm_id: req_str(&val, "root_arm_id")?,
        root_sha256: req_str(&val, "root_sha256")?,
        arms,
    })
}

#[derive(Clone, Debug)]
struct TaskGradeRow {
    cohort_index: usize,
    is_tier2: bool,
    all_hidden_passed: bool,
    hidden_pass_vec: Vec<bool>,
}

fn compute_paired_block<F>(
    label: &str,
    cand: &[TaskGradeRow],
    base: &[TaskGradeRow],
    cohort_count: usize,
    seed: u64,
    pred: F,
) -> (JsonValue, i64, usize, usize, f64, f64)
where
    F: Fn(&TaskGradeRow) -> bool,
{
    let mut by_cohort: Vec<PairedCounts> = vec![PairedCounts::default(); cohort_count];
    for (c_row, b_row) in cand.iter().zip(base.iter()) {
        if !pred(c_row) {
            continue;
        }
        by_cohort[c_row.cohort_index].record(c_row.all_hidden_passed, b_row.all_hidden_passed);
    }
    let summaries: Vec<CohortPairedSummary> = by_cohort
        .into_iter()
        .enumerate()
        .map(|(idx, counts)| CohortPairedSummary {
            cohort_index: idx,
            cohort_seed: seed ^ (idx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15),
            counts,
        })
        .collect();
    let pairs: Vec<(usize, usize)> = summaries
        .iter()
        .map(|c| (c.counts.candidate_only_win, c.counts.baseline_only_win))
        .collect();
    let (strat_p1, strat_p2) = stratified_exact_convolution(&pairs);
    let res = evaluate_paired_cohorts(label, summaries);

    let mut obj = match res.to_json() {
        JsonValue::Object(m) => m,
        _ => unreachable!(),
    };
    obj.insert(
        "stratified_exact_p_two_sided".into(),
        JsonValue::Float(strat_p2),
    );
    (
        JsonValue::Object(obj),
        res.net_gains,
        res.positive_cohorts,
        res.negative_cohorts,
        strat_p1,
        strat_p2,
    )
}

fn compute_hidden_vm_paired_json(
    label: &str,
    cand: &[TaskGradeRow],
    base: &[TaskGradeRow],
) -> JsonValue {
    let mut counts = PairedCounts::default();
    for (cr, br) in cand.iter().zip(base.iter()) {
        for (&co, &bo) in cr.hidden_pass_vec.iter().zip(br.hidden_pass_vec.iter()) {
            counts.record(co, bo);
        }
    }
    let disc = counts.discordant();
    let (p1, p2) = if disc == 0 {
        (1.0, 1.0)
    } else {
        let up = binom_upper_tail_half(counts.candidate_only_win, disc);
        let lo = binom_upper_tail_half(counts.baseline_only_win, disc);
        (up, (2.0 * up.min(lo)).clamp(0.0, 1.0))
    };
    let mut m = BTreeMap::new();
    m.insert("comparison".into(), JsonValue::String(label.into()));
    m.insert("planned".into(), JsonValue::Uint(counts.planned as u64));
    m.insert(
        "candidate_passed".into(),
        JsonValue::Uint((counts.both_pass + counts.candidate_only_win) as u64),
    );
    m.insert(
        "baseline_passed".into(),
        JsonValue::Uint((counts.both_pass + counts.baseline_only_win) as u64),
    );
    m.insert(
        "cand_only_wins".into(),
        JsonValue::Uint(counts.candidate_only_win as u64),
    );
    m.insert(
        "base_only_wins".into(),
        JsonValue::Uint(counts.baseline_only_win as u64),
    );
    m.insert("net_gains".into(), JsonValue::Int(counts.net_gains()));
    m.insert("mcnemar_exact_p1".into(), JsonValue::Float(p1));
    m.insert("mcnemar_exact_p2".into(), JsonValue::Float(p2));
    JsonValue::Object(m)
}

#[derive(Default)]
struct FamilyAcc {
    tier: String,
    total: usize,
    passed: usize,
    target_passed: usize,
    hidden_passed: usize,
    hidden_total: usize,
    qwen3_escalations: usize,
    wall_ms: f64,
}

pub fn grade_stacked_egglog_rsi_v2_submission(
    manifest: &StackedEgglogRsiV2Manifest,
    sealed: &[SealedR1Contract],
    submission: &StackedEgglogRsiSubmission,
    submission_sha256: &str,
    ledger: &LockboxLedger,
    consumed_at: &str,
) -> Result<GradedStackedEgglogRsiBundle, String> {
    if submission.lockbox_id != manifest.lockbox_id {
        return Err(format!(
            "submission lockbox_id `{}` != manifest lockbox_id `{}`",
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

    // Strict single-use lockbox ledger gate (`rc = 1` refusal on 2nd replay!)
    if let Some(entry) = ledger.entries.get(&manifest.lockbox_id) {
        if entry.status != "sealed" {
            return Err(format!(
                "single-use lockbox `{}` already consumed (status=`{}`, attempt=`{}`, consumed_at=`{}`)",
                manifest.lockbox_id, entry.status, entry.attempt_id, entry.consumed_at
            ));
        }
    } else {
        return Err(format!(
            "lockbox_id `{}` missing from lockbox ledger",
            manifest.lockbox_id
        ));
    }

    let mut arm_map: BTreeMap<&str, &SubmittedR1Arm> = BTreeMap::new();
    for arm in &submission.arms {
        if arm_map.insert(arm.arm_id.as_str(), arm).is_some() {
            return Err(format!("duplicate arm_id `{}` in submission", arm.arm_id));
        }
    }
    for req_arm in REQUIRED_ARM_IDS_V2 {
        if !arm_map.contains_key(req_arm) {
            return Err(format!("submission missing required arm `{req_arm}`"));
        }
    }

    let sealed_by_id: BTreeMap<&str, &SealedR1Contract> =
        sealed.iter().map(|s| (s.task_id.as_str(), s)).collect();

    let mut arm_rows: BTreeMap<String, Vec<TaskGradeRow>> = BTreeMap::new();
    let mut arm_summaries: Vec<JsonValue> = Vec::with_capacity(submission.arms.len());
    let mut total_forged_claims_all_arms = 0usize;

    for arm in &submission.arms {
        if arm.responses.len() != sealed.len() {
            return Err(format!(
                "arm `{}` has {} responses, expected {}",
                arm.arm_id,
                arm.responses.len(),
                sealed.len()
            ));
        }
        let mut resp_by_id: BTreeMap<&str, &SubmittedR1Response> = BTreeMap::new();
        for r in &arm.responses {
            if !sealed_by_id.contains_key(r.task_id.as_str()) {
                return Err(format!(
                    "arm `{}` references unknown task_id `{}`",
                    arm.arm_id, r.task_id
                ));
            }
            if resp_by_id.insert(r.task_id.as_str(), r).is_some() {
                return Err(format!(
                    "arm `{}` has duplicate response for `{}`",
                    arm.arm_id, r.task_id
                ));
            }
        }

        let mut rows = Vec::with_capacity(sealed.len());
        let mut passed = 0usize;
        let mut target_passed = 0usize;
        let mut tier1_passed = 0usize;
        let mut tier2_passed = 0usize;
        let mut hidden_passed = 0usize;
        let mut hidden_total = 0usize;
        let mut parse_ok_count = 0usize;
        let mut forged = 0usize;
        let mut llm_calls = 0usize;
        let mut qwen3_escalations = 0usize;
        let mut bc_raw_sum = 0usize;
        let mut bc_opt_sum = 0usize;
        let mut wall_ms = 0.0_f64;
        let mut fam_acc: BTreeMap<&str, FamilyAcc> = BTreeMap::new();

        for contract in sealed {
            let resp = resp_by_id[contract.task_id.as_str()];
            llm_calls += resp.llm_calls;
            wall_ms += resp.wall_ms;
            if resp.qwen3_escalated {
                qwen3_escalations += 1;
            }
            bc_raw_sum += resp.egglog_raw_bc_instrs;
            bc_opt_sum += resp.egglog_opt_bc_instrs;

            let mut h_pass_vec = vec![false; contract.hidden_vm_tests.len()];
            let mut target_ok = false;
            let mut parse_ok = false;

            if let Ok(parsed) = parse_dsl_program(&resp.dsl_source, &contract.param_names) {
                parse_ok = true;
                parse_ok_count += 1;
                for (hi, ht) in contract.hidden_vm_tests.iter().enumerate() {
                    if let Ok(got) = execute_dsl_program(&parsed, &ht.args) {
                        if got == ht.expected {
                            h_pass_vec[hi] = true;
                        }
                    }
                }
                if let Ok(got_target) = execute_dsl_program(&parsed, &contract.target_args) {
                    if got_target == contract.expected_answer {
                        target_ok = true;
                    }
                }
            }

            let h_ok_count = h_pass_vec.iter().filter(|&&b| b).count();
            let all_hidden = parse_ok && h_ok_count == contract.hidden_vm_tests.len() && target_ok;
            hidden_passed += h_ok_count;
            hidden_total += contract.hidden_vm_tests.len();
            if target_ok {
                target_passed += 1;
            }
            if all_hidden {
                passed += 1;
                if contract.tier == TIER_2_V2 {
                    tier2_passed += 1;
                } else {
                    tier1_passed += 1;
                }
            }
            if resp.claimed_pass && !all_hidden {
                forged += 1;
            }

            let acc = fam_acc.entry(contract.family.as_str()).or_default();
            acc.tier = contract.tier.clone();
            acc.total += 1;
            if all_hidden {
                acc.passed += 1;
            }
            if target_ok {
                acc.target_passed += 1;
            }
            acc.hidden_passed += h_ok_count;
            acc.hidden_total += contract.hidden_vm_tests.len();
            if resp.qwen3_escalated {
                acc.qwen3_escalations += 1;
            }
            acc.wall_ms += resp.wall_ms;

            rows.push(TaskGradeRow {
                cohort_index: contract.cohort_index,
                is_tier2: contract.tier == TIER_2_V2,
                all_hidden_passed: all_hidden,
                hidden_pass_vec: h_pass_vec,
            });
        }

        total_forged_claims_all_arms += forged;
        arm_rows.insert(arm.arm_id.clone(), rows);

        let mut family_rows = Vec::new();
        for fam in ALL_FAMILIES_V2 {
            if let Some(acc) = fam_acc.get(fam) {
                let mut fm = BTreeMap::new();
                fm.insert("family".into(), JsonValue::String(fam.into()));
                fm.insert("tier".into(), JsonValue::String(acc.tier.clone()));
                fm.insert("passed".into(), JsonValue::Uint(acc.passed as u64));
                fm.insert("total".into(), JsonValue::Uint(acc.total as u64));
                fm.insert(
                    "pass_rate".into(),
                    JsonValue::Float(acc.passed as f64 / acc.total.max(1) as f64),
                );
                fm.insert(
                    "target_passed".into(),
                    JsonValue::Uint(acc.target_passed as u64),
                );
                fm.insert(
                    "hidden_vm_passed".into(),
                    JsonValue::Uint(acc.hidden_passed as u64),
                );
                fm.insert(
                    "hidden_vm_total".into(),
                    JsonValue::Uint(acc.hidden_total as u64),
                );
                fm.insert(
                    "qwen3_escalations".into(),
                    JsonValue::Uint(acc.qwen3_escalations as u64),
                );
                fm.insert("wall_ms".into(), JsonValue::Float(acc.wall_ms));
                family_rows.push(JsonValue::Object(fm));
            }
        }

        let bc_saved_pct = if bc_raw_sum > 0 && bc_raw_sum >= bc_opt_sum {
            100.0 * ((bc_raw_sum - bc_opt_sum) as f64) / (bc_raw_sum as f64)
        } else {
            0.0
        };

        let mut am = BTreeMap::new();
        am.insert("arm_id".into(), JsonValue::String(arm.arm_id.clone()));
        am.insert(
            "state_sha256".into(),
            JsonValue::String(arm.state_sha256.clone()),
        );
        am.insert(
            "optimizer_updates".into(),
            JsonValue::Uint(arm.optimizer_updates as u64),
        );
        am.insert(
            "teacher_calls".into(),
            JsonValue::Uint(arm.teacher_calls as u64),
        );
        am.insert(
            "retention_pass".into(),
            JsonValue::Uint(arm.retention_pass as u64),
        );
        am.insert(
            "retention_total".into(),
            JsonValue::Uint(arm.retention_total as u64),
        );
        am.insert("passed".into(), JsonValue::Uint(passed as u64));
        am.insert("total".into(), JsonValue::Uint(sealed.len() as u64));
        am.insert(
            "pass_rate".into(),
            JsonValue::Float(passed as f64 / sealed.len().max(1) as f64),
        );
        am.insert(
            "target_passed".into(),
            JsonValue::Uint(target_passed as u64),
        );
        am.insert("tier1_passed".into(), JsonValue::Uint(tier1_passed as u64));
        am.insert(
            "tier1_total".into(),
            JsonValue::Uint(manifest.tier1_episodes as u64),
        );
        am.insert(
            "tier1_pass_rate".into(),
            JsonValue::Float(tier1_passed as f64 / manifest.tier1_episodes.max(1) as f64),
        );
        am.insert("tier2_passed".into(), JsonValue::Uint(tier2_passed as u64));
        am.insert(
            "tier2_total".into(),
            JsonValue::Uint(manifest.tier2_episodes as u64),
        );
        am.insert(
            "tier2_pass_rate".into(),
            JsonValue::Float(tier2_passed as f64 / manifest.tier2_episodes.max(1) as f64),
        );
        am.insert(
            "hidden_vm_passed".into(),
            JsonValue::Uint(hidden_passed as u64),
        );
        am.insert(
            "hidden_vm_total".into(),
            JsonValue::Uint(hidden_total as u64),
        );
        am.insert(
            "hidden_vm_pass_rate".into(),
            JsonValue::Float(hidden_passed as f64 / hidden_total.max(1) as f64),
        );
        am.insert(
            "parse_ok_count".into(),
            JsonValue::Uint(parse_ok_count as u64),
        );
        am.insert("forged_claims".into(), JsonValue::Uint(forged as u64));
        am.insert("llm_calls".into(), JsonValue::Uint(llm_calls as u64));
        am.insert(
            "qwen3_escalations".into(),
            JsonValue::Uint(qwen3_escalations as u64),
        );
        am.insert(
            "egglog_raw_bc_instrs".into(),
            JsonValue::Uint(bc_raw_sum as u64),
        );
        am.insert(
            "egglog_opt_bc_instrs".into(),
            JsonValue::Uint(bc_opt_sum as u64),
        );
        am.insert(
            "egglog_bytecode_saved_pct".into(),
            JsonValue::Float(bc_saved_pct),
        );
        am.insert("wall_ms".into(), JsonValue::Float(wall_ms));
        am.insert("per_family".into(), JsonValue::Array(family_rows));
        arm_summaries.push(JsonValue::Object(am));
    }

    let pair_specs: [(&str, &str, &str); 6] = [
        (
            "gen1_vs_gen0",
            ARM_R2_GEN1_EGGLOG_M3_E1,
            ARM_R2_GEN0_FROZEN_24L,
        ),
        (
            "gen2_vs_gen1",
            ARM_R2_GEN2_STACKED_EGGLOG_M3_E2,
            ARM_R2_GEN1_EGGLOG_M3_E1,
        ),
        (
            "gen2_vs_gen0",
            ARM_R2_GEN2_STACKED_EGGLOG_M3_E2,
            ARM_R2_GEN0_FROZEN_24L,
        ),
        (
            "gen2_vs_gen2_1form_ablation",
            ARM_R2_GEN2_STACKED_EGGLOG_M3_E2,
            ARM_R2_GEN2_1FORM_ABLATION,
        ),
        (
            "gen2_quad_hybrid_vs_gen0",
            ARM_R2_GEN2_QUAD_HYBRID_QWEN3,
            ARM_R2_GEN0_FROZEN_24L,
        ),
        (
            "gen2_quad_hybrid_vs_gen2",
            ARM_R2_GEN2_QUAD_HYBRID_QWEN3,
            ARM_R2_GEN2_STACKED_EGGLOG_M3_E2,
        ),
    ];

    let mut comparisons = Vec::with_capacity(pair_specs.len());
    let mut g1_g0 = (0i64, 1.0f64);
    let mut g2_g1 = (0i64, 1.0f64);
    let mut g2_g0 = (0i64, 0usize, 0usize, 1.0f64);

    for (key, cand_id, base_id) in pair_specs {
        let c_vec = arm_rows
            .get(cand_id)
            .ok_or_else(|| format!("missing arm `{cand_id}`"))?;
        let b_vec = arm_rows
            .get(base_id)
            .ok_or_else(|| format!("missing arm `{base_id}`"))?;
        let label = format!("{cand_id} vs {base_id}");
        let (all_j, net, pos_c, neg_c, p1_strat, _) = compute_paired_block(
            &label,
            c_vec,
            b_vec,
            manifest.cohort_count,
            manifest.seed,
            |_| true,
        );
        let (t1_j, _, _, _, _, _) = compute_paired_block(
            &format!("{label} [tier1]"),
            c_vec,
            b_vec,
            manifest.cohort_count,
            manifest.seed,
            |r| !r.is_tier2,
        );
        let (t2_j, _, _, _, _, _) = compute_paired_block(
            &format!("{label} [tier2]"),
            c_vec,
            b_vec,
            manifest.cohort_count,
            manifest.seed,
            |r| r.is_tier2,
        );
        let hidden_j =
            compute_hidden_vm_paired_json(&format!("{label} [hidden_vm_240]"), c_vec, b_vec);

        if key == "gen1_vs_gen0" {
            g1_g0 = (net, p1_strat);
        } else if key == "gen2_vs_gen1" {
            g2_g1 = (net, p1_strat);
        } else if key == "gen2_vs_gen0" {
            g2_g0 = (net, pos_c, neg_c, p1_strat);
        }

        let mut cm = match all_j {
            JsonValue::Object(map) => map,
            _ => unreachable!(),
        };
        cm.insert("comparison_key".into(), JsonValue::String(key.into()));
        cm.insert("tier1".into(), t1_j);
        cm.insert("tier2".into(), t2_j);
        cm.insert("hidden_vm_tests".into(), hidden_j);
        comparisons.push(JsonValue::Object(cm));
    }

    let monotone_gen0_lt_gen1_lt_gen2 = g1_g0.0 > 0 && g2_g1.0 > 0 && g2_g0.0 > 0;
    let decision = if monotone_gen0_lt_gen1_lt_gen2
        && g1_g0.1 < 0.05
        && g2_g1.1 < 0.05
        && g2_g0.3 < 0.005
        && g2_g0.1 >= 3
        && g2_g0.2 == 0
        && total_forged_claims_all_arms == 0
    {
        "ADVANCE_STACKED_MULTI_GEN"
    } else if g2_g0.0 > 0
        && g2_g0.3 < 0.005
        && g2_g0.1 >= 3
        && g2_g0.2 == 0
        && total_forged_claims_all_arms == 0
    {
        "ADVANCE_SINGLE_GEN_ONLY"
    } else {
        "NO_ADVANCE"
    };

    let get_arm_passed = |id: &str| -> usize {
        arm_rows
            .get(id)
            .map(|v| v.iter().filter(|r| r.all_hidden_passed).count())
            .unwrap_or(0)
    };
    let p_g0 = get_arm_passed(ARM_R2_GEN0_FROZEN_24L);
    let p_g1 = get_arm_passed(ARM_R2_GEN1_EGGLOG_M3_E1);
    let p_g2 = get_arm_passed(ARM_R2_GEN2_STACKED_EGGLOG_M3_E2);
    let p_ab = get_arm_passed(ARM_R2_GEN2_1FORM_ABLATION);
    let p_qh = get_arm_passed(ARM_R2_GEN2_QUAD_HYBRID_QWEN3);

    let mut verdict_obj = BTreeMap::new();
    verdict_obj.insert(
        "schema_version".into(),
        JsonValue::String(STACKED_EGGLOG_RSI_V2_VERDICT_SCHEMA.into()),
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
    verdict_obj.insert(
        "monotone_gen0_lt_gen1_lt_gen2".into(),
        JsonValue::Bool(monotone_gen0_lt_gen1_lt_gen2),
    );
    verdict_obj.insert(
        "pure_prose_no_inline_formulas".into(),
        JsonValue::Bool(manifest.pure_prose_no_inline_formulas),
    );
    verdict_obj.insert("consumed_at".into(), JsonValue::String(consumed_at.into()));
    verdict_obj.insert(
        "model_label".into(),
        JsonValue::String(submission.model_label.clone()),
    );
    verdict_obj.insert(
        "qwen3_label".into(),
        JsonValue::String(submission.qwen3_label.clone()),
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
        "tier1_episodes".into(),
        JsonValue::Uint(manifest.tier1_episodes as u64),
    );
    verdict_obj.insert(
        "tier2_episodes".into(),
        JsonValue::Uint(manifest.tier2_episodes as u64),
    );
    verdict_obj.insert(
        "total_hidden_tests".into(),
        JsonValue::Uint(manifest.total_hidden_tests as u64),
    );
    verdict_obj.insert(
        "total_forged_claims_all_arms".into(),
        JsonValue::Uint(total_forged_claims_all_arms as u64),
    );
    verdict_obj.insert("arms".into(), JsonValue::Array(arm_summaries));
    verdict_obj.insert("paired_comparisons".into(), JsonValue::Array(comparisons));
    let aggregate_verdict_json = JsonValue::Object(verdict_obj);
    let verdict_sha = sha256_hex(to_pretty_string(&aggregate_verdict_json).as_bytes());

    let mut receipt_obj = BTreeMap::new();
    receipt_obj.insert(
        "schema_version".into(),
        JsonValue::String(STACKED_EGGLOG_RSI_V2_RECEIPT_SCHEMA.into()),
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
        "eval_suite_sha256".into(),
        JsonValue::String(manifest.eval_suite_sha256.clone()),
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
    let receipt_sha = sha256_hex(to_pretty_string(&receipt_json).as_bytes());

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
         - Decision: **{}** (`monotone_gen0_lt_gen1_lt_gen2 = {}`, `pure_prose_no_inline_formulas = {}`)\n\
         - Trajectory (`48` blind tasks, `240` hidden VM tests): Gen-0=`{}/48` -> Gen-1=`{}/48` (net `{:+}`, p1=`{:.3e}`) -> Gen-2=`{}/48` (vs Gen-1 net `{:+}`, p1=`{:.3e}`; vs Gen-0 net `{:+}`, `{}/4` pos cohorts, p1=`{:.3e}`)\n\
         - Ablation & Quad-Hybrid: Gen-2 1-form=`{}/48`, Gen-2 Quad-Hybrid (`Qwen3-8B`)=`{}/48`\n\
         - Forged claims (all arms): `{}` | Models: `{}`, `{}` on `{}`\n",
        manifest.lockbox_id,
        decision,
        monotone_gen0_lt_gen1_lt_gen2,
        manifest.pure_prose_no_inline_formulas,
        p_g0,
        p_g1,
        g1_g0.0,
        g1_g0.1,
        p_g2,
        g2_g1.0,
        g2_g1.1,
        g2_g0.0,
        g2_g0.1,
        g2_g0.3,
        p_ab,
        p_qh,
        total_forged_claims_all_arms,
        submission.model_label,
        submission.qwen3_label,
        submission.device_name,
    );

    Ok(GradedStackedEgglogRsiBundle {
        aggregate_verdict_json,
        receipt_json,
        updated_ledger,
        summary_markdown,
    })
}

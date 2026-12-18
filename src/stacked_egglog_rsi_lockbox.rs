//! Independent single-use blind external lockbox (`envlab-stacked-egglog-rsi-lockbox-v1`)
//! for evaluating Wave R1: Closed Multi-Generation Stacked Self-Improvement
//! (`Gen-0 -> Gen-1 -> Gen-2`) Using Precedence-Aware Egglog `M = 3` Sleep Consolidation
//! (`OnixResearch/rsi-lab`).
//!
//! Pure Rust, zero external dependencies, `#![forbid(unsafe_code)]` (crate-wide).
//!
//! Lockbox structure (`4` cohorts x `12` tasks = `48` strictly stripped blind tasks,
//! `240` hidden VM tests):
//! - `24` Tier-1 unseen compositional tasks (`6`/cohort, `12` per family across `2` brand-new
//!   straight-line compositional families):
//!   1. `r1_lock_t1_port_container_tariff` (7 params: ceiling division + gross weight + port fee + rebate)
//!   2. `r1_lock_t1_substation_load_bill` (7 params: free allowance + 2-tier piecewise rates + clamp)
//! - `24` Tier-2 unseen harder multi-stage stateful loop tasks (`6`/cohort, `12` per family across
//!   `2` brand-new stateful loop families):
//!   3. `r1_lock_t2_thermal_vault_schedule` (7 params: stateful clamped `for`-loop + post-loop levy)
//!   4. `r1_lock_t2_reservoir_decay_ledger` (7 params: stateful integer-division decay clamped `for`-loop + unit fee)
//!
//! Zero-leakage guarantees:
//! - `0%` family, parameter-signature, or prompt overlap with Wave E2/E3/Y6/Y7/W/R1-DEV suites.
//! - Public pack (`public_tasks.json`) exposes ONLY `task_id`, `cohort_index`, `episode_index`,
//!   self-contained natural-language `prompt`, and `expected: {}`. ZERO `tier`, ZERO `family`,
//!   ZERO `expected_answer`, ZERO `hidden_vm_tests`, ZERO `reference_dsl`, ZERO `param_names`!
//! - Verified clean (`48/48`, `0` findings) by `crate::prompt_lint::lint_lockbox_pack`.
//! - Independent pure-Rust sandboxed DSL parser + bounded integer VM executes every submitted
//!   `fn solve(...) { ... }` program across all `5` hidden VM tests per task (`240` hidden VM
//!   tests per arm x `5` arms = `1,200` hidden VM executions), computing exact 1-sided and
//!   2-sided within-cohort stratified convolution & McNemar p-values for:
//!   - `Gen-1 vs Gen-0` (`arm_r1_gen1_egglog_m3_e1` vs `arm_r1_gen0_frozen_24l`)
//!   - `Gen-2 vs Gen-1` (`arm_r1_gen2_stacked_egglog_m3_e2` vs `arm_r1_gen1_egglog_m3_e1`)
//!   - `Gen-2 vs Gen-0` (`arm_r1_gen2_stacked_egglog_m3_e2` vs `arm_r1_gen0_frozen_24l`)
//!   - `Gen-2 vs Gen-2 1-form ablation` (`arm_r1_gen2_stacked_egglog_m3_e2` vs `arm_r1_gen2_1form_ablation`)
//!   - `Gen-2 Quad-Hybrid vs Gen-0` & `Gen-2 Quad-Hybrid vs Gen-2`
//! - Enforces strict single-use consumption via `lockbox_ledger.json` (`rc = 1` refusal on 2nd replay).

use crate::json::{parse_bounded_bytes, to_pretty_string, JsonValue, ParseLimits};
use crate::json::{req_bool, req_i64, req_nonneg_f64, req_str, req_u64, req_usize};
use crate::prompt_lint::lint_lockbox_pack;
use crate::rsi::{LockboxConsumptionReceipt, LockboxLedger};
use crate::sha256::sha256_hex;
use crate::stats::{
    binom_upper_tail_half, evaluate_paired_cohorts, stratified_exact_convolution,
    CohortPairedSummary, PairedCounts,
};
use std::collections::{BTreeMap, BTreeSet};

pub const STACKED_EGGLOG_RSI_LOCKBOX_ID: &str = "envlab-stacked-egglog-rsi-lockbox-v1";
pub const STACKED_EGGLOG_RSI_MANIFEST_SCHEMA: &str =
    "environment-lab.stacked-egglog-rsi-manifest.v1";
pub const STACKED_EGGLOG_RSI_PUBLIC_SCHEMA: &str =
    "environment-lab.stacked-egglog-rsi-public-tasks.v1";
pub const STACKED_EGGLOG_RSI_SEALED_SCHEMA: &str =
    "environment-lab.stacked-egglog-rsi-sealed-contracts.v1";
pub const STACKED_EGGLOG_RSI_EXPORT_RECEIPT_SCHEMA: &str =
    "environment-lab.stacked-egglog-rsi-export-receipt.v1";
pub const STACKED_EGGLOG_RSI_SUBMISSION_SCHEMA: &str =
    "environment-lab.stacked-egglog-rsi-submission.v1";
pub const STACKED_EGGLOG_RSI_VERDICT_SCHEMA: &str = "environment-lab.stacked-egglog-rsi-verdict.v1";
pub const STACKED_EGGLOG_RSI_RECEIPT_SCHEMA: &str = "environment-lab.stacked-egglog-rsi-receipt.v1";

pub const COHORT_COUNT: usize = 4;
pub const EPISODES_PER_COHORT: usize = 12;
pub const TOTAL_EPISODES: usize = COHORT_COUNT * EPISODES_PER_COHORT; // 48
pub const TIER1_EPISODES: usize = 24;
pub const TIER2_EPISODES: usize = 24;
pub const HIDDEN_TESTS_PER_TASK: usize = 5;
pub const TOTAL_HIDDEN_TESTS: usize = TOTAL_EPISODES * HIDDEN_TESTS_PER_TASK; // 240
pub const LOCKBOX_SEED_V1: u64 = 0xE17B_2026_1129_A101;

pub const TIER_1: &str = "tier1";
pub const TIER_2: &str = "tier2";

pub const FAMILY_T1_PORT_CONTAINER: &str = "r1_lock_t1_port_container_tariff";
pub const FAMILY_T1_SUBSTATION_BILL: &str = "r1_lock_t1_substation_load_bill";
pub const FAMILY_T2_THERMAL_VAULT: &str = "r1_lock_t2_thermal_vault_schedule";
pub const FAMILY_T2_RESERVOIR_DECAY: &str = "r1_lock_t2_reservoir_decay_ledger";

pub const ALL_FAMILIES: [&str; 4] = [
    FAMILY_T1_PORT_CONTAINER,
    FAMILY_T1_SUBSTATION_BILL,
    FAMILY_T2_THERMAL_VAULT,
    FAMILY_T2_RESERVOIR_DECAY,
];

pub const ARM_GEN0_FROZEN_24L: &str = "arm_r1_gen0_frozen_24l";
pub const ARM_GEN1_EGGLOG_M3_E1: &str = "arm_r1_gen1_egglog_m3_e1";
pub const ARM_GEN2_STACKED_EGGLOG_M3_E2: &str = "arm_r1_gen2_stacked_egglog_m3_e2";
pub const ARM_GEN2_1FORM_ABLATION: &str = "arm_r1_gen2_1form_ablation";
pub const ARM_GEN2_QUAD_HYBRID_QWEN3: &str = "arm_r1_gen2_quad_hybrid_qwen3";

pub const REQUIRED_ARM_IDS: [&str; 5] = [
    ARM_GEN0_FROZEN_24L,
    ARM_GEN1_EGGLOG_M3_E1,
    ARM_GEN2_STACKED_EGGLOG_M3_E2,
    ARM_GEN2_1FORM_ABLATION,
    ARM_GEN2_QUAD_HYBRID_QWEN3,
];

/// Banned family names from E2/E3/Y6/Y7/W/R1-DEV suites to verify programmatic 0% overlap.
pub const BANNED_PRIOR_FAMILIES: [&str; 26] = [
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
];

// ---------------------------------------------------------------------------
// Deterministic Local SplitMix64 RNG (independent of rsi-lab seeds)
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

pub fn eval_t1_port_container_tariff(
    boxes: i64,
    deck_cap: i64,
    box_kg: i64,
    hull_kg: i64,
    rate_kg: i64,
    port_fee: i64,
    rebate_pct: i64,
) -> i64 {
    let decks = (boxes + deck_cap - 1) / deck_cap;
    let total_kg = boxes * box_kg + decks * hull_kg;
    let gross = total_kg * rate_kg + decks * port_fee;
    gross - (gross * rebate_pct) / 100
}

pub fn eval_t1_substation_load_bill(
    mwh: i64,
    base_mwh: i64,
    mid_lim: i64,
    std_px: i64,
    peak_px: i64,
    floor_usd: i64,
    ceil_usd: i64,
) -> i64 {
    let net_mwh = (mwh - base_mwh).max(0);
    let p1 = net_mwh.min(mid_lim) * std_px;
    let p2 = (net_mwh - mid_lim).max(0) * peak_px;
    let raw = p1 + p2;
    raw.max(floor_usd).min(ceil_usd)
}

pub fn eval_t2_thermal_vault_schedule(
    core_k: i64,
    vent_k: i64,
    add_k: i64,
    min_k: i64,
    max_k: i64,
    epochs: i64,
    levy_pct: i64,
) -> i64 {
    let mut cur = core_k;
    for _ in 0..epochs {
        cur = (cur - vent_k + add_k).max(min_k).min(max_k);
    }
    cur + (cur * levy_pct) / 100
}

pub fn eval_t2_reservoir_decay_ledger(
    vol_l: i64,
    drain_div: i64,
    inflow_l: i64,
    lo_vol: i64,
    hi_vol: i64,
    shifts: i64,
    unit_fee: i64,
) -> i64 {
    let mut cur = vol_l;
    for _ in 0..shifts {
        cur = (cur - cur / drain_div + inflow_l).max(lo_vol).min(hi_vol);
    }
    cur * unit_fee
}

// ---------------------------------------------------------------------------
// Independent Pure-Rust Sandboxed DSL Parser + Bounded Integer VM
// ---------------------------------------------------------------------------

const MAX_DSL_STMTS: usize = 128;
const MAX_DSL_EXPR_DEPTH: usize = 32;
const MAX_DSL_LOOP_ITERS: i64 = 256;
const MAX_DSL_FUEL: usize = 8_192;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Tok {
    Ident(String),
    Int(i64),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    PlusEq,
    MinusEq,
    StarEq,
    DotDot,
    DotDotEq,
    Dot,
    Colon,
    Arrow,
    LParen,
    RParen,
    LBrace,
    RBrace,
    Comma,
    Semi,
    Eq,
    EqEq,
    Neq,
    Lt,
    Le,
    Gt,
    Ge,
    AndAnd,
    OrOr,
    Bang,
}

fn tokenize_dsl(src: &str) -> Result<Vec<Tok>, String> {
    let bytes = src.as_bytes();
    let n = bytes.len();
    let mut i = 0usize;
    let mut out = Vec::new();
    while i < n {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < n && bytes[i + 1] == b'/' {
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < n && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            out.push(Tok::Ident(src[start..i].to_string()));
            continue;
        }
        if b.is_ascii_digit() {
            let start = i;
            while i < n && (bytes[i].is_ascii_digit() || bytes[i] == b'_') {
                i += 1;
            }
            let cleaned: String = src[start..i].chars().filter(|&c| c != '_').collect();
            let v = cleaned
                .parse::<i64>()
                .map_err(|e| format!("invalid integer literal `{}`: {e}", &src[start..i]))?;
            out.push(Tok::Int(v));
            continue;
        }
        if i + 2 < n && &bytes[i..i + 3] == b"..=" {
            out.push(Tok::DotDotEq);
            i += 3;
            continue;
        }
        if i + 1 < n {
            match &bytes[i..i + 2] {
                b".." => {
                    out.push(Tok::DotDot);
                    i += 2;
                    continue;
                }
                b"+=" => {
                    out.push(Tok::PlusEq);
                    i += 2;
                    continue;
                }
                b"-=" => {
                    out.push(Tok::MinusEq);
                    i += 2;
                    continue;
                }
                b"*=" => {
                    out.push(Tok::StarEq);
                    i += 2;
                    continue;
                }
                b"->" => {
                    out.push(Tok::Arrow);
                    i += 2;
                    continue;
                }
                b"==" => {
                    out.push(Tok::EqEq);
                    i += 2;
                    continue;
                }
                b"!=" => {
                    out.push(Tok::Neq);
                    i += 2;
                    continue;
                }
                b"<=" => {
                    out.push(Tok::Le);
                    i += 2;
                    continue;
                }
                b">=" => {
                    out.push(Tok::Ge);
                    i += 2;
                    continue;
                }
                b"&&" => {
                    out.push(Tok::AndAnd);
                    i += 2;
                    continue;
                }
                b"||" => {
                    out.push(Tok::OrOr);
                    i += 2;
                    continue;
                }
                _ => {}
            }
        }
        let tok = match b {
            b'+' => Tok::Plus,
            b'-' => Tok::Minus,
            b'*' => Tok::Star,
            b'/' => Tok::Slash,
            b'%' => Tok::Percent,
            b'.' => Tok::Dot,
            b':' => Tok::Colon,
            b'(' => Tok::LParen,
            b')' => Tok::RParen,
            b'{' => Tok::LBrace,
            b'}' => Tok::RBrace,
            b',' => Tok::Comma,
            b';' => Tok::Semi,
            b'=' => Tok::Eq,
            b'<' => Tok::Lt,
            b'>' => Tok::Gt,
            b'!' => Tok::Bang,
            other => {
                return Err(format!("unexpected character `{}` in DSL", other as char));
            }
        };
        out.push(tok);
        i += 1;
    }
    Ok(out)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Neq,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

#[derive(Clone, Debug)]
enum DslExpr {
    Int(i64),
    Var(String),
    Neg(Box<DslExpr>),
    Not(Box<DslExpr>),
    Bin(BinOp, Box<DslExpr>, Box<DslExpr>),
    Call(String, Vec<DslExpr>),
    Cond {
        cond: Box<DslExpr>,
        then_br: Box<DslExpr>,
        else_br: Box<DslExpr>,
    },
}

#[derive(Clone, Debug)]
enum DslStmt {
    Assign(String, DslExpr),
    Return(DslExpr),
    If {
        cond: DslExpr,
        then_body: Vec<DslStmt>,
        else_body: Vec<DslStmt>,
    },
    ForRange {
        var: String,
        start: DslExpr,
        end: DslExpr,
        inclusive: bool,
        body: Vec<DslStmt>,
    },
}

#[derive(Clone, Debug)]
pub struct ParsedDslProgram {
    pub param_names: Vec<String>,
    stmts: Vec<DslStmt>,
}

struct DslParser {
    toks: Vec<Tok>,
    pos: usize,
}

impl DslParser {
    fn new(toks: Vec<Tok>) -> Self {
        Self { toks, pos: 0 }
    }

    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn peek_n(&self, off: usize) -> Option<&Tok> {
        self.toks.get(self.pos + off)
    }

    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }

    fn eat(&mut self, expected: &Tok) -> bool {
        if self.peek() == Some(expected) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn eat_kw(&mut self, kw: &str) -> bool {
        if matches!(self.peek(), Some(Tok::Ident(s)) if s == kw) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, expected: &Tok) -> Result<(), String> {
        if self.eat(expected) {
            Ok(())
        } else {
            Err(format!("expected {:?}, got {:?}", expected, self.peek()))
        }
    }

    fn expect_ident(&mut self) -> Result<String, String> {
        match self.next() {
            Some(Tok::Ident(s)) => Ok(s),
            other => Err(format!("expected identifier, got {other:?}")),
        }
    }

    fn parse_program(&mut self, expected_params: &[String]) -> Result<ParsedDslProgram, String> {
        // Optional `pub` before `fn solve(...)`
        let _ = self.eat_kw("pub");
        if !self.eat_kw("fn") {
            return Err("DSL program must start with `fn solve(...)`".into());
        }
        let fn_name = self.expect_ident()?;
        if fn_name != "solve" {
            return Err(format!("expected function name `solve`, got `{fn_name}`"));
        }
        self.expect(&Tok::LParen)?;
        let mut params = Vec::new();
        while self.peek() != Some(&Tok::RParen) {
            let _ = self.eat_kw("mut");
            let p = self.expect_ident()?;
            // Optional Rust type annotation `: i64`
            if self.eat(&Tok::Colon) {
                let _ty = self.expect_ident()?;
            }
            params.push(p);
            if !self.eat(&Tok::Comma) {
                break;
            }
        }
        self.expect(&Tok::RParen)?;
        // Optional return type `-> i64`
        if self.eat(&Tok::Arrow) {
            let _ret_ty = self.expect_ident()?;
        }
        if params != expected_params {
            return Err(format!(
                "parameter signature mismatch: got {:?}, expected {:?}",
                params, expected_params
            ));
        }
        let stmts = self.parse_block(0)?;
        if stmts.is_empty() {
            return Err("empty function body".into());
        }
        Ok(ParsedDslProgram {
            param_names: params,
            stmts,
        })
    }

    fn parse_block(&mut self, depth: usize) -> Result<Vec<DslStmt>, String> {
        if depth > 12 {
            return Err("block nesting limit exceeded".into());
        }
        self.expect(&Tok::LBrace)?;
        let mut stmts = Vec::new();
        while self.peek() != Some(&Tok::RBrace) {
            if self.peek().is_none() {
                return Err("unclosed `{` block".into());
            }
            if stmts.len() >= MAX_DSL_STMTS {
                return Err("statement limit exceeded".into());
            }
            stmts.push(self.parse_stmt(depth)?);
            while self.eat(&Tok::Semi) {}
        }
        self.expect(&Tok::RBrace)?;
        Ok(stmts)
    }

    fn parse_stmt(&mut self, depth: usize) -> Result<DslStmt, String> {
        if self.eat_kw("return") {
            let expr = self.parse_expr(0)?;
            let _ = self.eat(&Tok::Semi);
            return Ok(DslStmt::Return(expr));
        }
        if self.eat_kw("for") {
            let var = self.expect_ident()?;
            if !self.eat_kw("in") {
                return Err("expected `in` after `for <var>`".into());
            }
            let start = self.parse_expr(0)?;
            let inclusive = if self.eat(&Tok::DotDotEq) {
                true
            } else if self.eat(&Tok::DotDot) {
                false
            } else {
                return Err("expected `..` or `..=` in `for` range".into());
            };
            let end = self.parse_expr(0)?;
            let body = self.parse_block(depth + 1)?;
            return Ok(DslStmt::ForRange {
                var,
                start,
                end,
                inclusive,
                body,
            });
        }
        if self.eat_kw("if") {
            let cond = self.parse_expr(0)?;
            let then_body = self.parse_block(depth + 1)?;
            let else_body = if self.eat_kw("else") {
                if matches!(self.peek(), Some(Tok::Ident(s)) if s == "if") {
                    vec![self.parse_stmt(depth + 1)?]
                } else {
                    self.parse_block(depth + 1)?
                }
            } else {
                Vec::new()
            };
            return Ok(DslStmt::If {
                cond,
                then_body,
                else_body,
            });
        }
        let had_let = self.eat_kw("let");
        if had_let {
            let _ = self.eat_kw("mut");
        }
        let is_assign = matches!(
            (self.peek(), self.peek_n(1)),
            (
                Some(Tok::Ident(_)),
                Some(Tok::Eq | Tok::PlusEq | Tok::MinusEq | Tok::StarEq | Tok::Colon)
            )
        );
        if had_let || is_assign {
            let name = self.expect_ident()?;
            if self.eat(&Tok::Colon) {
                let _ty = self.expect_ident()?;
            }
            match self.next() {
                Some(Tok::Eq) => {
                    let expr = self.parse_expr(0)?;
                    let _ = self.eat(&Tok::Semi);
                    Ok(DslStmt::Assign(name, expr))
                }
                Some(Tok::PlusEq) => {
                    let rhs = self.parse_expr(0)?;
                    let _ = self.eat(&Tok::Semi);
                    Ok(DslStmt::Assign(
                        name.clone(),
                        DslExpr::Bin(BinOp::Add, Box::new(DslExpr::Var(name)), Box::new(rhs)),
                    ))
                }
                Some(Tok::MinusEq) => {
                    let rhs = self.parse_expr(0)?;
                    let _ = self.eat(&Tok::Semi);
                    Ok(DslStmt::Assign(
                        name.clone(),
                        DslExpr::Bin(BinOp::Sub, Box::new(DslExpr::Var(name)), Box::new(rhs)),
                    ))
                }
                Some(Tok::StarEq) => {
                    let rhs = self.parse_expr(0)?;
                    let _ = self.eat(&Tok::Semi);
                    Ok(DslStmt::Assign(
                        name.clone(),
                        DslExpr::Bin(BinOp::Mul, Box::new(DslExpr::Var(name)), Box::new(rhs)),
                    ))
                }
                other => Err(format!("expected assignment operator, got {other:?}")),
            }
        } else {
            // Implicit tail return expression (Rust style without `return`)
            let expr = self.parse_expr(0)?;
            let _ = self.eat(&Tok::Semi);
            Ok(DslStmt::Return(expr))
        }
    }

    fn parse_expr(&mut self, depth: usize) -> Result<DslExpr, String> {
        if depth > MAX_DSL_EXPR_DEPTH {
            return Err("expression depth limit exceeded".into());
        }
        if self.eat_kw("if") {
            let cond = self.parse_expr(depth + 1)?;
            self.expect(&Tok::LBrace)?;
            let then_br = self.parse_expr(depth + 1)?;
            let _ = self.eat(&Tok::Semi);
            self.expect(&Tok::RBrace)?;
            if !self.eat_kw("else") {
                return Err("`if` expression requires `else` branch".into());
            }
            let else_br = if matches!(self.peek(), Some(Tok::Ident(s)) if s == "if") {
                self.parse_expr(depth + 1)?
            } else {
                self.expect(&Tok::LBrace)?;
                let e = self.parse_expr(depth + 1)?;
                let _ = self.eat(&Tok::Semi);
                self.expect(&Tok::RBrace)?;
                e
            };
            return Ok(DslExpr::Cond {
                cond: Box::new(cond),
                then_br: Box::new(then_br),
                else_br: Box::new(else_br),
            });
        }
        self.parse_or(depth)
    }

    fn parse_or(&mut self, depth: usize) -> Result<DslExpr, String> {
        let mut lhs = self.parse_and(depth)?;
        while self.eat(&Tok::OrOr) {
            let rhs = self.parse_and(depth + 1)?;
            lhs = DslExpr::Bin(BinOp::Or, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_and(&mut self, depth: usize) -> Result<DslExpr, String> {
        let mut lhs = self.parse_cmp(depth)?;
        while self.eat(&Tok::AndAnd) {
            let rhs = self.parse_cmp(depth + 1)?;
            lhs = DslExpr::Bin(BinOp::And, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_cmp(&mut self, depth: usize) -> Result<DslExpr, String> {
        let mut lhs = self.parse_add(depth)?;
        loop {
            let op = match self.peek() {
                Some(Tok::EqEq) => BinOp::Eq,
                Some(Tok::Neq) => BinOp::Neq,
                Some(Tok::Lt) => BinOp::Lt,
                Some(Tok::Le) => BinOp::Le,
                Some(Tok::Gt) => BinOp::Gt,
                Some(Tok::Ge) => BinOp::Ge,
                _ => break,
            };
            self.pos += 1;
            let rhs = self.parse_add(depth + 1)?;
            lhs = DslExpr::Bin(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_add(&mut self, depth: usize) -> Result<DslExpr, String> {
        let mut lhs = self.parse_mul(depth)?;
        loop {
            let op = match self.peek() {
                Some(Tok::Plus) => BinOp::Add,
                Some(Tok::Minus) => BinOp::Sub,
                _ => break,
            };
            self.pos += 1;
            let rhs = self.parse_mul(depth + 1)?;
            lhs = DslExpr::Bin(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_mul(&mut self, depth: usize) -> Result<DslExpr, String> {
        let mut lhs = self.parse_unary(depth)?;
        loop {
            let op = match self.peek() {
                Some(Tok::Star) => BinOp::Mul,
                Some(Tok::Slash) => BinOp::Div,
                Some(Tok::Percent) => BinOp::Mod,
                _ => break,
            };
            self.pos += 1;
            let rhs = self.parse_unary(depth + 1)?;
            lhs = DslExpr::Bin(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self, depth: usize) -> Result<DslExpr, String> {
        if self.eat(&Tok::Minus) {
            let inner = self.parse_unary(depth + 1)?;
            return Ok(DslExpr::Neg(Box::new(inner)));
        }
        if self.eat(&Tok::Bang) {
            let inner = self.parse_unary(depth + 1)?;
            return Ok(DslExpr::Not(Box::new(inner)));
        }
        self.parse_postfix(depth)
    }

    fn parse_postfix(&mut self, depth: usize) -> Result<DslExpr, String> {
        let mut expr = self.parse_primary(depth)?;
        while self.eat(&Tok::Dot) {
            let method = self.expect_ident()?;
            self.expect(&Tok::LParen)?;
            let mut args = vec![expr];
            while self.peek() != Some(&Tok::RParen) {
                args.push(self.parse_expr(depth + 1)?);
                if !self.eat(&Tok::Comma) {
                    break;
                }
            }
            self.expect(&Tok::RParen)?;
            expr = DslExpr::Call(method, args);
        }
        Ok(expr)
    }

    fn parse_primary(&mut self, depth: usize) -> Result<DslExpr, String> {
        if depth > MAX_DSL_EXPR_DEPTH {
            return Err("expression depth limit exceeded".into());
        }
        if self.eat(&Tok::LParen) {
            let inner = self.parse_expr(depth + 1)?;
            self.expect(&Tok::RParen)?;
            return Ok(inner);
        }
        if matches!(self.peek(), Some(Tok::Ident(s)) if s == "if") {
            return self.parse_expr(depth + 1);
        }
        match self.next() {
            Some(Tok::Int(v)) => Ok(DslExpr::Int(v)),
            Some(Tok::Ident(name)) => {
                if self.eat(&Tok::LParen) {
                    let mut args = Vec::new();
                    while self.peek() != Some(&Tok::RParen) {
                        args.push(self.parse_expr(depth + 1)?);
                        if !self.eat(&Tok::Comma) {
                            break;
                        }
                    }
                    self.expect(&Tok::RParen)?;
                    Ok(DslExpr::Call(name, args))
                } else {
                    Ok(DslExpr::Var(name))
                }
            }
            other => Err(format!("unexpected token in expression: {other:?}")),
        }
    }
}

pub fn parse_dsl_program(
    src: &str,
    expected_params: &[String],
) -> Result<ParsedDslProgram, String> {
    let trimmed = src.trim();
    if trimmed.is_empty() {
        return Err("empty DSL program".into());
    }
    let toks = tokenize_dsl(trimmed)?;
    let mut parser = DslParser::new(toks);
    parser.parse_program(expected_params)
}

fn eval_dsl_expr(
    expr: &DslExpr,
    env: &BTreeMap<String, i64>,
    fuel: &mut usize,
) -> Result<i64, String> {
    if *fuel == 0 {
        return Err("VM fuel exhausted".into());
    }
    *fuel -= 1;
    match expr {
        DslExpr::Int(v) => Ok(*v),
        DslExpr::Var(name) => env
            .get(name)
            .copied()
            .ok_or_else(|| format!("undefined variable `{name}`")),
        DslExpr::Neg(a) => eval_dsl_expr(a, env, fuel)?
            .checked_neg()
            .ok_or_else(|| "integer overflow in negation".into()),
        DslExpr::Not(a) => Ok(if eval_dsl_expr(a, env, fuel)? == 0 {
            1
        } else {
            0
        }),
        DslExpr::Bin(op, a, b) => {
            if *op == BinOp::And {
                let lv = eval_dsl_expr(a, env, fuel)?;
                if lv == 0 {
                    return Ok(0);
                }
                let rv = eval_dsl_expr(b, env, fuel)?;
                return Ok(if rv != 0 { 1 } else { 0 });
            }
            if *op == BinOp::Or {
                let lv = eval_dsl_expr(a, env, fuel)?;
                if lv != 0 {
                    return Ok(1);
                }
                let rv = eval_dsl_expr(b, env, fuel)?;
                return Ok(if rv != 0 { 1 } else { 0 });
            }
            let lv = eval_dsl_expr(a, env, fuel)?;
            let rv = eval_dsl_expr(b, env, fuel)?;
            match op {
                BinOp::Add => lv
                    .checked_add(rv)
                    .ok_or_else(|| "integer overflow in `+`".into()),
                BinOp::Sub => lv
                    .checked_sub(rv)
                    .ok_or_else(|| "integer overflow in `-`".into()),
                BinOp::Mul => lv
                    .checked_mul(rv)
                    .ok_or_else(|| "integer overflow in `*`".into()),
                BinOp::Div => {
                    if rv == 0 {
                        Err("division by zero".into())
                    } else {
                        lv.checked_div(rv)
                            .ok_or_else(|| "integer overflow in `/`".into())
                    }
                }
                BinOp::Mod => {
                    if rv == 0 {
                        Err("modulo by zero".into())
                    } else {
                        lv.checked_rem(rv)
                            .ok_or_else(|| "integer overflow in `%`".into())
                    }
                }
                BinOp::Eq => Ok(if lv == rv { 1 } else { 0 }),
                BinOp::Neq => Ok(if lv != rv { 1 } else { 0 }),
                BinOp::Lt => Ok(if lv < rv { 1 } else { 0 }),
                BinOp::Le => Ok(if lv <= rv { 1 } else { 0 }),
                BinOp::Gt => Ok(if lv > rv { 1 } else { 0 }),
                BinOp::Ge => Ok(if lv >= rv { 1 } else { 0 }),
                BinOp::And | BinOp::Or => unreachable!(),
            }
        }
        DslExpr::Call(name, args) => {
            let mut vals = Vec::with_capacity(args.len());
            for a in args {
                vals.push(eval_dsl_expr(a, env, fuel)?);
            }
            match (name.as_str(), vals.as_slice()) {
                ("min", [a, b]) => Ok((*a).min(*b)),
                ("max", [a, b]) => Ok((*a).max(*b)),
                ("clamp", [x, lo, hi]) => Ok((*x).max(*lo).min(*hi)),
                ("abs", [x]) => x
                    .checked_abs()
                    .ok_or_else(|| "integer overflow in `abs`".into()),
                _ => Err(format!("unknown builtin `{name}` with {} args", vals.len())),
            }
        }
        DslExpr::Cond {
            cond,
            then_br,
            else_br,
        } => {
            if eval_dsl_expr(cond, env, fuel)? != 0 {
                eval_dsl_expr(then_br, env, fuel)
            } else {
                eval_dsl_expr(else_br, env, fuel)
            }
        }
    }
}

fn eval_dsl_stmts(
    stmts: &[DslStmt],
    env: &mut BTreeMap<String, i64>,
    fuel: &mut usize,
) -> Result<Option<i64>, String> {
    for stmt in stmts {
        if *fuel == 0 {
            return Err("VM fuel exhausted".into());
        }
        *fuel -= 1;
        match stmt {
            DslStmt::Assign(name, expr) => {
                let v = eval_dsl_expr(expr, env, fuel)?;
                env.insert(name.clone(), v);
            }
            DslStmt::Return(expr) => {
                let v = eval_dsl_expr(expr, env, fuel)?;
                return Ok(Some(v));
            }
            DslStmt::If {
                cond,
                then_body,
                else_body,
            } => {
                let branch = if eval_dsl_expr(cond, env, fuel)? != 0 {
                    then_body
                } else {
                    else_body
                };
                if let Some(ret) = eval_dsl_stmts(branch, env, fuel)? {
                    return Ok(Some(ret));
                }
            }
            DslStmt::ForRange {
                var,
                start,
                end,
                inclusive,
                body,
            } => {
                let s = eval_dsl_expr(start, env, fuel)?;
                let e = eval_dsl_expr(end, env, fuel)?;
                let count = if *inclusive {
                    e.saturating_sub(s).saturating_add(1).max(0)
                } else {
                    e.saturating_sub(s).max(0)
                };
                if count > MAX_DSL_LOOP_ITERS {
                    return Err(format!("loop iteration limit exceeded ({count})"));
                }
                for idx in (s..).take(count as usize) {
                    env.insert(var.clone(), idx);
                    if let Some(ret) = eval_dsl_stmts(body, env, fuel)? {
                        return Ok(Some(ret));
                    }
                }
            }
        }
    }
    Ok(None)
}

pub fn execute_dsl_program(prog: &ParsedDslProgram, args: &[i64]) -> Result<i64, String> {
    if args.len() != prog.param_names.len() {
        return Err(format!(
            "arity mismatch: got {}, expected {}",
            args.len(),
            prog.param_names.len()
        ));
    }
    let mut env = BTreeMap::new();
    for (name, &val) in prog.param_names.iter().zip(args.iter()) {
        env.insert(name.clone(), val);
    }
    let mut fuel = MAX_DSL_FUEL;
    eval_dsl_stmts(&prog.stmts, &mut env, &mut fuel)?
        .ok_or_else(|| "DSL program terminated without return value".into())
}

// ---------------------------------------------------------------------------
// Lockbox Data Structures: Manifest, Sealed Contracts, Submissions, Verdict
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StackedEgglogRsiManifest {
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
    pub public_tasks_sha256: String,
    pub sealed_contracts_sha256: String,
    pub eval_suite_sha256: String,
    pub cohort_digests: BTreeMap<String, String>,
    pub task_digests: BTreeMap<String, String>,
}

impl StackedEgglogRsiManifest {
    pub fn to_json(&self) -> JsonValue {
        let mut m = BTreeMap::new();
        m.insert(
            "schema_version".into(),
            JsonValue::String(STACKED_EGGLOG_RSI_MANIFEST_SCHEMA.into()),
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
        if schema != STACKED_EGGLOG_RSI_MANIFEST_SCHEMA {
            return Err(format!("unsupported manifest schema `{schema}`"));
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
            public_tasks_sha256: req_str(&val, "public_tasks_sha256")?,
            sealed_contracts_sha256: req_str(&val, "sealed_contracts_sha256")?,
            eval_suite_sha256: req_str(&val, "eval_suite_sha256")?,
            cohort_digests,
            task_digests,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HiddenVmTest {
    pub args: Vec<i64>,
    pub expected: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealedR1Contract {
    pub task_id: String,
    pub cohort_index: usize,
    pub episode_index: usize,
    pub tier: String,
    pub family: String,
    pub param_names: Vec<String>,
    pub target_args: Vec<i64>,
    pub expected_answer: i64,
    pub hidden_vm_tests: Vec<HiddenVmTest>,
    pub reference_dsl: String,
}

#[derive(Clone, Debug)]
pub struct GeneratedStackedEgglogRsiLockbox {
    pub manifest: StackedEgglogRsiManifest,
    pub public_tasks_json: JsonValue,
    pub sealed_contracts_json: JsonValue,
    pub initial_ledger: LockboxLedger,
}

#[derive(Clone, Debug)]
pub struct SubmittedR1Response {
    pub task_id: String,
    pub dsl_source: String,
    pub answer: Option<i64>,
    pub claimed_pass: bool,
    pub wall_ms: f64,
    pub llm_calls: usize,
    pub qwen3_escalated: bool,
    pub egglog_raw_bc_instrs: usize,
    pub egglog_opt_bc_instrs: usize,
}

#[derive(Clone, Debug)]
pub struct SubmittedR1Arm {
    pub arm_id: String,
    pub state_sha256: String,
    pub optimizer_updates: usize,
    pub teacher_calls: usize,
    pub retention_pass: usize,
    pub retention_total: usize,
    pub responses: Vec<SubmittedR1Response>,
}

#[derive(Clone, Debug)]
pub struct StackedEgglogRsiSubmission {
    pub lockbox_id: String,
    pub attempt_id: String,
    pub model_label: String,
    pub qwen3_label: String,
    pub device_name: String,
    pub candidate_arm_id: String,
    pub candidate_sha256: String,
    pub root_arm_id: String,
    pub root_sha256: String,
    pub arms: Vec<SubmittedR1Arm>,
}

#[derive(Clone, Debug)]
pub struct GradedStackedEgglogRsiBundle {
    pub aggregate_verdict_json: JsonValue,
    pub receipt_json: JsonValue,
    pub updated_ledger: LockboxLedger,
    pub summary_markdown: String,
}

// ---------------------------------------------------------------------------
// Deterministic Lockbox Generator (`4 x 12 = 48` tasks, `240` hidden VM tests)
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

fn gen_t1_port_container(rng: &mut Rng64, idx: usize) -> RawTask {
    let deck_cap = rng.range_i64(14, 34);
    let boxes = rng.range_i64(145, 780);
    let box_kg = rng.range_i64(12, 32);
    let hull_kg = rng.range_i64(120, 380);
    let rate_kg = rng.range_i64(3, 11);
    let port_fee = rng.range_i64(150, 520);
    let rebate_pct = rng.range_i64(6, 22);
    let exp = eval_t1_port_container_tariff(
        boxes, deck_cap, box_kg, hull_kg, rate_kg, port_fee, rebate_pct,
    );

    let c1 = (13, 5, 4, 12, 2, 18, 10);
    let c1o = eval_t1_port_container_tariff(c1.0, c1.1, c1.2, c1.3, c1.4, c1.5, c1.6);
    let c2 = (10, 5, 6, 10, 3, 20, 15);
    let c2o = eval_t1_port_container_tariff(c2.0, c2.1, c2.2, c2.3, c2.4, c2.5, c2.6);

    let exact_mult = deck_cap * 4;
    let plus_one = deck_cap * 3 + 1;
    let odd_cnt = deck_cap * 5 + 3 + (idx as i64 % 3);
    let hidden = vec![
        HiddenVmTest {
            args: vec![exact_mult, deck_cap, box_kg, hull_kg, rate_kg, port_fee, 11],
            expected: eval_t1_port_container_tariff(
                exact_mult, deck_cap, box_kg, hull_kg, rate_kg, port_fee, 11,
            ),
        },
        HiddenVmTest {
            args: vec![plus_one, deck_cap, box_kg, hull_kg, rate_kg, port_fee, 17],
            expected: eval_t1_port_container_tariff(
                plus_one, deck_cap, box_kg, hull_kg, rate_kg, port_fee, 17,
            ),
        },
        HiddenVmTest {
            args: vec![odd_cnt, deck_cap, box_kg, hull_kg, rate_kg, port_fee, 13],
            expected: eval_t1_port_container_tariff(
                odd_cnt, deck_cap, box_kg, hull_kg, rate_kg, port_fee, 13,
            ),
        },
        HiddenVmTest {
            args: vec![1, deck_cap, box_kg, hull_kg, rate_kg, port_fee, 19],
            expected: eval_t1_port_container_tariff(
                1, deck_cap, box_kg, hull_kg, rate_kg, port_fee, 19,
            ),
        },
        HiddenVmTest {
            args: vec![
                boxes, deck_cap, box_kg, hull_kg, rate_kg, port_fee, rebate_pct,
            ],
            expected: exp,
        },
    ];

    let prompt = format!(
        "Compute port container freight tariff after dock rebate (exact integer).\n\
         Given integer inputs: boxes, deck_cap, box_kg, hull_kg, rate_kg, port_fee, rebate_pct.\n\
         Rule: Compute decks = (boxes + deck_cap - 1) / deck_cap (ceiling integer division). Compute total_kg = boxes * box_kg + decks * hull_kg. Compute gross = total_kg * rate_kg + decks * port_fee. Return gross - (gross * rebate_pct) / 100.\n\
         Public check 1: boxes = {}, deck_cap = {}, box_kg = {}, hull_kg = {}, rate_kg = {}, port_fee = {}, rebate_pct = {} => {c1o}\n\
         Public check 2: boxes = {}, deck_cap = {}, box_kg = {}, hull_kg = {}, rate_kg = {}, port_fee = {}, rebate_pct = {} => {c2o}\n\
         Target query: boxes = {boxes}, deck_cap = {deck_cap}, box_kg = {box_kg}, hull_kg = {hull_kg}, rate_kg = {rate_kg}, port_fee = {port_fee}, rebate_pct = {rebate_pct}.\n\
         Return the exact integer answer for the target query.",
        c1.0, c1.1, c1.2, c1.3, c1.4, c1.5, c1.6, c2.0, c2.1, c2.2, c2.3, c2.4, c2.5, c2.6
    );

    RawTask {
        tier: TIER_1,
        family: FAMILY_T1_PORT_CONTAINER,
        param_names: vec![
            "boxes".into(),
            "deck_cap".into(),
            "box_kg".into(),
            "hull_kg".into(),
            "rate_kg".into(),
            "port_fee".into(),
            "rebate_pct".into(),
        ],
        prompt,
        target_args: vec![boxes, deck_cap, box_kg, hull_kg, rate_kg, port_fee, rebate_pct],
        expected_answer: exp,
        hidden_vm_tests: hidden,
        reference_dsl: "fn solve(boxes, deck_cap, box_kg, hull_kg, rate_kg, port_fee, rebate_pct) {\n    decks = (boxes + deck_cap - 1) / deck_cap\n    total_kg = boxes * box_kg + decks * hull_kg\n    gross = total_kg * rate_kg + decks * port_fee\n    return gross - (gross * rebate_pct) / 100\n}".into(),
    }
}

fn gen_t1_substation_bill(rng: &mut Rng64, idx: usize) -> RawTask {
    let base_mwh = rng.range_i64(55, 145);
    let mid_lim = rng.range_i64(170, 410);
    let mwh = base_mwh + mid_lim + rng.range_i64(85, 510);
    let std_px = rng.range_i64(9, 22);
    let peak_px = std_px + rng.range_i64(11, 25);
    let raw_bill =
        eval_t1_substation_load_bill(mwh, base_mwh, mid_lim, std_px, peak_px, 0, i64::MAX / 4);
    let floor_usd = rng.range_i64(360, 920);
    let ceil_usd = if idx % 2 == 0 {
        (raw_bill - rng.range_i64(220, 1_400)).max(floor_usd + 250)
    } else {
        raw_bill + rng.range_i64(420, 2_400)
    };
    let exp =
        eval_t1_substation_load_bill(mwh, base_mwh, mid_lim, std_px, peak_px, floor_usd, ceil_usd);

    let c1 = (120, 20, 60, 10, 20, 200, 1500);
    let c1o = eval_t1_substation_load_bill(c1.0, c1.1, c1.2, c1.3, c1.4, c1.5, c1.6);
    let c2 = (12, 20, 60, 10, 20, 200, 1500);
    let c2o = eval_t1_substation_load_bill(c2.0, c2.1, c2.2, c2.3, c2.4, c2.5, c2.6);

    let m_low = (base_mwh - 18).max(1);
    let m_mid = base_mwh + mid_lim / 2;
    let m_high = base_mwh + mid_lim * 3;
    let hidden = vec![
        HiddenVmTest {
            args: vec![
                m_low, base_mwh, mid_lim, std_px, peak_px, floor_usd, ceil_usd,
            ],
            expected: eval_t1_substation_load_bill(
                m_low, base_mwh, mid_lim, std_px, peak_px, floor_usd, ceil_usd,
            ),
        },
        HiddenVmTest {
            args: vec![
                m_mid, base_mwh, mid_lim, std_px, peak_px, floor_usd, ceil_usd,
            ],
            expected: eval_t1_substation_load_bill(
                m_mid, base_mwh, mid_lim, std_px, peak_px, floor_usd, ceil_usd,
            ),
        },
        HiddenVmTest {
            args: vec![
                m_high, base_mwh, mid_lim, std_px, peak_px, floor_usd, ceil_usd,
            ],
            expected: eval_t1_substation_load_bill(
                m_high, base_mwh, mid_lim, std_px, peak_px, floor_usd, ceil_usd,
            ),
        },
        HiddenVmTest {
            args: vec![
                base_mwh, base_mwh, mid_lim, std_px, peak_px, floor_usd, ceil_usd,
            ],
            expected: eval_t1_substation_load_bill(
                base_mwh, base_mwh, mid_lim, std_px, peak_px, floor_usd, ceil_usd,
            ),
        },
        HiddenVmTest {
            args: vec![mwh, base_mwh, mid_lim, std_px, peak_px, floor_usd, ceil_usd],
            expected: exp,
        },
    ];

    let prompt = format!(
        "Compute bounded two-tier substation power load bill (exact integer).\n\
         Given integer inputs: mwh, base_mwh, mid_lim, std_px, peak_px, floor_usd, ceil_usd.\n\
         Rule: Compute net_mwh = (if mwh > base_mwh {{ mwh - base_mwh }} else {{ 0 }}). Compute p1 = min(net_mwh, mid_lim) * std_px and p2 = (if net_mwh > mid_lim {{ net_mwh - mid_lim }} else {{ 0 }}) * peak_px. Let raw = p1 + p2. Return min(max(raw, floor_usd), ceil_usd).\n\
         Public check 1: mwh = {}, base_mwh = {}, mid_lim = {}, std_px = {}, peak_px = {}, floor_usd = {}, ceil_usd = {} => {c1o}\n\
         Public check 2: mwh = {}, base_mwh = {}, mid_lim = {}, std_px = {}, peak_px = {}, floor_usd = {}, ceil_usd = {} => {c2o}\n\
         Target query: mwh = {mwh}, base_mwh = {base_mwh}, mid_lim = {mid_lim}, std_px = {std_px}, peak_px = {peak_px}, floor_usd = {floor_usd}, ceil_usd = {ceil_usd}.\n\
         Return the exact integer answer for the target query.",
        c1.0, c1.1, c1.2, c1.3, c1.4, c1.5, c1.6, c2.0, c2.1, c2.2, c2.3, c2.4, c2.5, c2.6
    );

    RawTask {
        tier: TIER_1,
        family: FAMILY_T1_SUBSTATION_BILL,
        param_names: vec![
            "mwh".into(),
            "base_mwh".into(),
            "mid_lim".into(),
            "std_px".into(),
            "peak_px".into(),
            "floor_usd".into(),
            "ceil_usd".into(),
        ],
        prompt,
        target_args: vec![mwh, base_mwh, mid_lim, std_px, peak_px, floor_usd, ceil_usd],
        expected_answer: exp,
        hidden_vm_tests: hidden,
        reference_dsl: "fn solve(mwh, base_mwh, mid_lim, std_px, peak_px, floor_usd, ceil_usd) {\n    net_mwh = max(0, mwh - base_mwh)\n    p1 = min(net_mwh, mid_lim) * std_px\n    p2 = max(0, net_mwh - mid_lim) * peak_px\n    raw = p1 + p2\n    return clamp(raw, floor_usd, ceil_usd)\n}".into(),
    }
}

fn gen_t2_thermal_vault(rng: &mut Rng64, idx: usize) -> RawTask {
    let min_k = rng.range_i64(140, 260);
    let max_k = min_k + rng.range_i64(190, 380);
    let core_k = rng.range_i64(min_k, max_k);
    let vent_k = rng.range_i64(25, 80);
    let add_k = rng.range_i64(20, 90);
    let epochs = rng.range_i64(4, 11);
    let levy_pct = rng.range_i64(7, 23);
    let exp = eval_t2_thermal_vault_schedule(core_k, vent_k, add_k, min_k, max_k, epochs, levy_pct);

    let c1 = (100, 30, 10, 50, 150, 4, 10);
    let c1o = eval_t2_thermal_vault_schedule(c1.0, c1.1, c1.2, c1.3, c1.4, c1.5, c1.6);
    let c2 = (120, 10, 40, 60, 160, 3, 20);
    let c2o = eval_t2_thermal_vault_schedule(c2.0, c2.1, c2.2, c2.3, c2.4, c2.5, c2.6);

    let h_drop = vent_k + 45;
    let h_rise = add_k + 55;
    let h_ep = epochs + 3 + (idx as i64 % 3);
    let hidden = vec![
        HiddenVmTest {
            args: vec![core_k, h_drop, 10, min_k, max_k, 6, levy_pct],
            expected: eval_t2_thermal_vault_schedule(core_k, h_drop, 10, min_k, max_k, 6, levy_pct),
        },
        HiddenVmTest {
            args: vec![core_k, 10, h_rise, min_k, max_k, 5, levy_pct],
            expected: eval_t2_thermal_vault_schedule(core_k, 10, h_rise, min_k, max_k, 5, levy_pct),
        },
        HiddenVmTest {
            args: vec![min_k + 15, vent_k, add_k, min_k, max_k, h_ep, 13],
            expected: eval_t2_thermal_vault_schedule(
                min_k + 15,
                vent_k,
                add_k,
                min_k,
                max_k,
                h_ep,
                13,
            ),
        },
        HiddenVmTest {
            args: vec![max_k - 10, 15, 15, min_k, max_k, 2, 17],
            expected: eval_t2_thermal_vault_schedule(max_k - 10, 15, 15, min_k, max_k, 2, 17),
        },
        HiddenVmTest {
            args: vec![core_k, vent_k, add_k, min_k, max_k, epochs, levy_pct],
            expected: exp,
        },
    ];

    let prompt = format!(
        "Simulate bounded thermal vault temperature schedule with post-cycle levy (exact integer).\n\
         Given integer inputs: core_k, vent_k, add_k, min_k, max_k, epochs, levy_pct.\n\
         Rule: Start cur = core_k. Repeat epochs times: update cur = min(max(cur - vent_k + add_k, min_k), max_k). After the loop, return cur + (cur * levy_pct) / 100.\n\
         Public check 1: core_k = {}, vent_k = {}, add_k = {}, min_k = {}, max_k = {}, epochs = {}, levy_pct = {} => {c1o}\n\
         Public check 2: core_k = {}, vent_k = {}, add_k = {}, min_k = {}, max_k = {}, epochs = {}, levy_pct = {} => {c2o}\n\
         Target query: core_k = {core_k}, vent_k = {vent_k}, add_k = {add_k}, min_k = {min_k}, max_k = {max_k}, epochs = {epochs}, levy_pct = {levy_pct}.\n\
         Return the exact integer answer for the target query.",
        c1.0, c1.1, c1.2, c1.3, c1.4, c1.5, c1.6, c2.0, c2.1, c2.2, c2.3, c2.4, c2.5, c2.6
    );

    RawTask {
        tier: TIER_2,
        family: FAMILY_T2_THERMAL_VAULT,
        param_names: vec![
            "core_k".into(),
            "vent_k".into(),
            "add_k".into(),
            "min_k".into(),
            "max_k".into(),
            "epochs".into(),
            "levy_pct".into(),
        ],
        prompt,
        target_args: vec![core_k, vent_k, add_k, min_k, max_k, epochs, levy_pct],
        expected_answer: exp,
        hidden_vm_tests: hidden,
        reference_dsl: "fn solve(core_k, vent_k, add_k, min_k, max_k, epochs, levy_pct) {\n    cur = core_k\n    for i in 0..epochs {\n        cur = min(max(cur - vent_k + add_k, min_k), max_k)\n    }\n    return cur + (cur * levy_pct) / 100\n}".into(),
    }
}

fn gen_t2_reservoir_decay(rng: &mut Rng64, idx: usize) -> RawTask {
    let lo_vol = rng.range_i64(110, 240);
    let hi_vol = lo_vol + rng.range_i64(220, 440);
    let vol_l = rng.range_i64(lo_vol, hi_vol);
    let drain_div = rng.range_i64(4, 10);
    let inflow_l = rng.range_i64(35, 115);
    let shifts = rng.range_i64(4, 10);
    let unit_fee = rng.range_i64(4, 15);
    let exp = eval_t2_reservoir_decay_ledger(
        vol_l, drain_div, inflow_l, lo_vol, hi_vol, shifts, unit_fee,
    );

    let c1 = (200, 5, 30, 80, 300, 4, 3);
    let c1o = eval_t2_reservoir_decay_ledger(c1.0, c1.1, c1.2, c1.3, c1.4, c1.5, c1.6);
    let c2 = (120, 4, 80, 90, 260, 3, 5);
    let c2o = eval_t2_reservoir_decay_ledger(c2.0, c2.1, c2.2, c2.3, c2.4, c2.5, c2.6);

    let s_extra = shifts + 2 + (idx as i64 % 3);
    let hidden = vec![
        HiddenVmTest {
            args: vec![hi_vol, 3, 10, lo_vol, hi_vol, 6, unit_fee],
            expected: eval_t2_reservoir_decay_ledger(hi_vol, 3, 10, lo_vol, hi_vol, 6, unit_fee),
        },
        HiddenVmTest {
            args: vec![lo_vol, 8, 130, lo_vol, hi_vol, 5, unit_fee],
            expected: eval_t2_reservoir_decay_ledger(lo_vol, 8, 130, lo_vol, hi_vol, 5, unit_fee),
        },
        HiddenVmTest {
            args: vec![vol_l, drain_div, inflow_l, lo_vol, hi_vol, s_extra, 7],
            expected: eval_t2_reservoir_decay_ledger(
                vol_l, drain_div, inflow_l, lo_vol, hi_vol, s_extra, 7,
            ),
        },
        HiddenVmTest {
            args: vec![(lo_vol + hi_vol) / 2, 5, 40, lo_vol, hi_vol, 1, 9],
            expected: eval_t2_reservoir_decay_ledger(
                (lo_vol + hi_vol) / 2,
                5,
                40,
                lo_vol,
                hi_vol,
                1,
                9,
            ),
        },
        HiddenVmTest {
            args: vec![vol_l, drain_div, inflow_l, lo_vol, hi_vol, shifts, unit_fee],
            expected: exp,
        },
    ];

    let prompt = format!(
        "Simulate bounded reservoir volume decay ledger with final unit fee (exact integer).\n\
         Given integer inputs: vol_l, drain_div, inflow_l, lo_vol, hi_vol, shifts, unit_fee.\n\
         Rule: Start cur = vol_l. Repeat shifts times: update cur = min(max(cur - cur / drain_div + inflow_l, lo_vol), hi_vol). After the loop, return cur * unit_fee.\n\
         Public check 1: vol_l = {}, drain_div = {}, inflow_l = {}, lo_vol = {}, hi_vol = {}, shifts = {}, unit_fee = {} => {c1o}\n\
         Public check 2: vol_l = {}, drain_div = {}, inflow_l = {}, lo_vol = {}, hi_vol = {}, shifts = {}, unit_fee = {} => {c2o}\n\
         Target query: vol_l = {vol_l}, drain_div = {drain_div}, inflow_l = {inflow_l}, lo_vol = {lo_vol}, hi_vol = {hi_vol}, shifts = {shifts}, unit_fee = {unit_fee}.\n\
         Return the exact integer answer for the target query.",
        c1.0, c1.1, c1.2, c1.3, c1.4, c1.5, c1.6, c2.0, c2.1, c2.2, c2.3, c2.4, c2.5, c2.6
    );

    RawTask {
        tier: TIER_2,
        family: FAMILY_T2_RESERVOIR_DECAY,
        param_names: vec![
            "vol_l".into(),
            "drain_div".into(),
            "inflow_l".into(),
            "lo_vol".into(),
            "hi_vol".into(),
            "shifts".into(),
            "unit_fee".into(),
        ],
        prompt,
        target_args: vec![vol_l, drain_div, inflow_l, lo_vol, hi_vol, shifts, unit_fee],
        expected_answer: exp,
        hidden_vm_tests: hidden,
        reference_dsl: "fn solve(vol_l, drain_div, inflow_l, lo_vol, hi_vol, shifts, unit_fee) {\n    cur = vol_l\n    for i in 0..shifts {\n        cur = min(max(cur - cur / drain_div + inflow_l, lo_vol), hi_vol)\n    }\n    return cur * unit_fee\n}".into(),
    }
}

pub fn generate_stacked_egglog_rsi_lockbox(
    lockbox_id: &str,
) -> Result<GeneratedStackedEgglogRsiLockbox, String> {
    let mut rng = Rng64::new(LOCKBOX_SEED_V1);

    // Programmatically verify 0% family overlap with all banned prior suites
    let banned_set: BTreeSet<&str> = BANNED_PRIOR_FAMILIES.iter().copied().collect();
    for fam in ALL_FAMILIES {
        if banned_set.contains(fam) {
            return Err(format!(
                "lockbox family `{fam}` collides with banned prior family"
            ));
        }
    }

    let mut public_rows = Vec::with_capacity(TOTAL_EPISODES);
    let mut sealed_rows = Vec::with_capacity(TOTAL_EPISODES);
    let mut cohort_digests = BTreeMap::new();
    let mut task_digests = BTreeMap::new();
    let mut seen_prompts = BTreeSet::new();
    let mut eval_suite_buf = String::new();

    for c in 0..COHORT_COUNT {
        let mut cohort_raw: Vec<RawTask> = Vec::with_capacity(EPISODES_PER_COHORT);
        for k in 0..3 {
            let idx = c * 3 + k;
            cohort_raw.push(gen_t1_port_container(&mut rng, idx));
            cohort_raw.push(gen_t1_substation_bill(&mut rng, idx));
            cohort_raw.push(gen_t2_thermal_vault(&mut rng, idx));
            cohort_raw.push(gen_t2_reservoir_decay(&mut rng, idx));
        }
        rng.shuffle(&mut cohort_raw);

        let mut cohort_hash_input = String::new();
        for (e, raw) in cohort_raw.into_iter().enumerate() {
            // Independently verify reference DSL passes 5/5 hidden VM tests in sandboxed VM!
            let parsed = parse_dsl_program(&raw.reference_dsl, &raw.param_names)?;
            if raw.hidden_vm_tests.len() != HIDDEN_TESTS_PER_TASK {
                return Err(format!(
                    "expected {} hidden VM tests, got {}",
                    HIDDEN_TESTS_PER_TASK,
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
                return Err("duplicate prompt detected in lockbox".into());
            }

            let task_id = format!("r1_egglog_v1_c{c}_e{e:02}");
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

            // Public task: strictly stripped (`expected: {}`, ZERO tier/family/answer/tests!)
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
        JsonValue::String(STACKED_EGGLOG_RSI_PUBLIC_SCHEMA.into()),
    );
    pub_root.insert("lockbox_id".into(), JsonValue::String(lockbox_id.into()));
    pub_root.insert("cohort_count".into(), JsonValue::Uint(COHORT_COUNT as u64));
    pub_root.insert(
        "episodes_per_cohort".into(),
        JsonValue::Uint(EPISODES_PER_COHORT as u64),
    );
    pub_root.insert(
        "total_episodes".into(),
        JsonValue::Uint(TOTAL_EPISODES as u64),
    );
    pub_root.insert("tasks".into(), JsonValue::Array(public_rows));
    let public_tasks_json = JsonValue::Object(pub_root);

    let mut sealed_root = BTreeMap::new();
    sealed_root.insert(
        "schema_version".into(),
        JsonValue::String(STACKED_EGGLOG_RSI_SEALED_SCHEMA.into()),
    );
    sealed_root.insert("lockbox_id".into(), JsonValue::String(lockbox_id.into()));
    sealed_root.insert("contracts".into(), JsonValue::Array(sealed_rows));
    let sealed_contracts_json = JsonValue::Object(sealed_root);

    let pub_str = to_pretty_string(&public_tasks_json);
    let sealed_str = to_pretty_string(&sealed_contracts_json);

    // Mandatory prompt_lint hygiene gate (`48/48` clean, `0` findings!)
    let lint_report = lint_lockbox_pack(pub_str.as_bytes(), ParseLimits::default())?;
    if !lint_report.passed || lint_report.clean_tasks != TOTAL_EPISODES {
        return Err(format!(
            "prompt_lint failed on `{lockbox_id}`: clean={}/{}, findings={}",
            lint_report.clean_tasks, lint_report.total_tasks, lint_report.total_findings
        ));
    }

    let manifest = StackedEgglogRsiManifest {
        lockbox_id: lockbox_id.into(),
        population_id: lockbox_id.into(),
        cohort_count: COHORT_COUNT,
        episodes_per_cohort: EPISODES_PER_COHORT,
        total_episodes: TOTAL_EPISODES,
        tier1_episodes: TIER1_EPISODES,
        tier2_episodes: TIER2_EPISODES,
        hidden_tests_per_task: HIDDEN_TESTS_PER_TASK,
        total_hidden_tests: TOTAL_HIDDEN_TESTS,
        seed: LOCKBOX_SEED_V1,
        prompt_lint_passed: lint_report.passed,
        public_tasks_sha256: sha256_hex(pub_str.as_bytes()),
        sealed_contracts_sha256: sha256_hex(sealed_str.as_bytes()),
        eval_suite_sha256: sha256_hex(eval_suite_buf.as_bytes()),
        cohort_digests,
        task_digests,
    };

    verify_stacked_egglog_rsi_public_zero_leak(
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

    Ok(GeneratedStackedEgglogRsiLockbox {
        manifest,
        public_tasks_json,
        sealed_contracts_json,
        initial_ledger,
    })
}

pub fn build_stacked_egglog_rsi_export_receipt(manifest: &StackedEgglogRsiManifest) -> JsonValue {
    let mut m = BTreeMap::new();
    m.insert(
        "schema_version".into(),
        JsonValue::String(STACKED_EGGLOG_RSI_EXPORT_RECEIPT_SCHEMA.into()),
    );
    m.insert(
        "lockbox_id".into(),
        JsonValue::String(manifest.lockbox_id.clone()),
    );
    m.insert(
        "total_episodes".into(),
        JsonValue::Uint(manifest.total_episodes as u64),
    );
    m.insert(
        "prompt_lint_passed".into(),
        JsonValue::Bool(manifest.prompt_lint_passed),
    );
    m.insert(
        "public_tasks_sha256".into(),
        JsonValue::String(manifest.public_tasks_sha256.clone()),
    );
    m.insert(
        "eval_suite_sha256".into(),
        JsonValue::String(manifest.eval_suite_sha256.clone()),
    );
    JsonValue::Object(m)
}

// ---------------------------------------------------------------------------
// Zero-Leak Verification & Parsing
// ---------------------------------------------------------------------------

pub fn verify_stacked_egglog_rsi_public_zero_leak(
    public_bytes: &[u8],
    manifest: Option<&StackedEgglogRsiManifest>,
    limits: ParseLimits,
) -> Result<(), String> {
    let val = parse_bounded_bytes(public_bytes, limits).map_err(|e| e.to_string())?;
    let obj = val
        .as_object()
        .ok_or("public_tasks.json root must be a JSON object")?;
    let schema = req_str(&val, "schema_version")?;
    if schema != STACKED_EGGLOG_RSI_PUBLIC_SCHEMA {
        return Err(format!("unexpected public_tasks schema `{schema}`"));
    }
    for forbidden in [
        "sealed_contracts",
        "contracts",
        "expected_answer",
        "hidden_vm_tests",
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
        .ok_or("`tasks` must be an array")?;
    if tasks.len() != TOTAL_EPISODES {
        return Err(format!(
            "expected {} public tasks, got {}",
            TOTAL_EPISODES,
            tasks.len()
        ));
    }
    let mut seen_ids = BTreeSet::new();
    for (idx, t) in tasks.iter().enumerate() {
        let tobj = t
            .as_object()
            .ok_or_else(|| format!("tasks[{idx}] must be an object"))?;
        for forbidden in [
            "expected_answer",
            "family",
            "tier",
            "hidden_vm_tests",
            "reference_dsl",
            "param_names",
            "target_args",
        ] {
            if tobj.contains_key(forbidden) {
                return Err(format!(
                    "leakage firewall: tasks[{idx}] leaks sealed key `{forbidden}`"
                ));
            }
        }
        let exp = tobj
            .get("expected")
            .and_then(JsonValue::as_object)
            .ok_or_else(|| format!("tasks[{idx}] missing `expected: {{}}`"))?;
        if !exp.is_empty() {
            return Err(format!(
                "leakage firewall: tasks[{idx}] has non-empty `expected`"
            ));
        }
        let tid = req_str(t, "task_id")?;
        if !seen_ids.insert(tid.clone()) {
            return Err(format!("duplicate task_id `{tid}`"));
        }
        let prompt = req_str(t, "prompt")?;
        if let Some(m) = manifest {
            if let Some(want_digest) = m.task_digests.get(&tid) {
                let got_digest = sha256_hex(prompt.as_bytes());
                if &got_digest != want_digest {
                    return Err(format!("prompt digest mismatch on `{tid}`"));
                }
            } else {
                return Err(format!("task `{tid}` missing from manifest task_digests"));
            }
        }
    }
    Ok(())
}

pub fn parse_stacked_egglog_rsi_sealed_contracts(
    raw: &[u8],
    limits: ParseLimits,
) -> Result<Vec<SealedR1Contract>, String> {
    let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
    let schema = req_str(&val, "schema_version")?;
    if schema != STACKED_EGGLOG_RSI_SEALED_SCHEMA {
        return Err(format!("unsupported sealed schema `{schema}`"));
    }
    let arr = val
        .req_field("contracts")?
        .as_array()
        .ok_or("`contracts` must be an array")?;
    let mut out = Vec::with_capacity(arr.len());
    for (idx, item) in arr.iter().enumerate() {
        let pnames_arr = item
            .req_field("param_names")?
            .as_array()
            .ok_or_else(|| format!("contracts[{idx}].param_names must be array"))?;
        let mut param_names = Vec::with_capacity(pnames_arr.len());
        for p in pnames_arr {
            param_names.push(p.as_str().ok_or("param_name must be string")?.to_string());
        }
        let targs_arr = item
            .req_field("target_args")?
            .as_array()
            .ok_or_else(|| format!("contracts[{idx}].target_args must be array"))?;
        let mut target_args = Vec::with_capacity(targs_arr.len());
        for a in targs_arr {
            target_args.push(a.as_i64().ok_or("target_arg must be i64")?);
        }
        let h_arr = item
            .req_field("hidden_vm_tests")?
            .as_array()
            .ok_or_else(|| format!("contracts[{idx}].hidden_vm_tests must be array"))?;
        let mut hidden_vm_tests = Vec::with_capacity(h_arr.len());
        for ht in h_arr {
            let args_arr = ht
                .req_field("args")?
                .as_array()
                .ok_or("hidden_vm_test.args must be array")?;
            let mut args = Vec::with_capacity(args_arr.len());
            for a in args_arr {
                args.push(a.as_i64().ok_or("hidden_vm_test arg must be i64")?);
            }
            hidden_vm_tests.push(HiddenVmTest {
                args,
                expected: req_i64(ht, "expected")?,
            });
        }
        out.push(SealedR1Contract {
            task_id: req_str(item, "task_id")?,
            cohort_index: req_usize(item, "cohort_index")?,
            episode_index: req_usize(item, "episode_index")?,
            tier: req_str(item, "tier")?,
            family: req_str(item, "family")?,
            param_names,
            target_args,
            expected_answer: req_i64(item, "expected_answer")?,
            hidden_vm_tests,
            reference_dsl: req_str(item, "reference_dsl")?,
        });
    }
    Ok(out)
}

pub fn parse_stacked_egglog_rsi_submission(
    raw: &[u8],
    limits: ParseLimits,
) -> Result<StackedEgglogRsiSubmission, String> {
    let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
    let schema = req_str(&val, "schema_version")?;
    if schema != STACKED_EGGLOG_RSI_SUBMISSION_SCHEMA {
        return Err(format!("unsupported submission schema `{schema}`"));
    }
    let arms_arr = val
        .req_field("arms")?
        .as_array()
        .ok_or("submission `arms` must be an array")?;
    let mut arms = Vec::with_capacity(arms_arr.len());
    for a in arms_arr {
        let resp_arr = a
            .req_field("responses")?
            .as_array()
            .ok_or("arm `responses` must be an array")?;
        let mut responses = Vec::with_capacity(resp_arr.len());
        for r in resp_arr {
            let answer = match r.req_field("answer")? {
                JsonValue::Null => None,
                v => Some(v.as_i64().ok_or("response `answer` must be i64 or null")?),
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

// ---------------------------------------------------------------------------
// Independent Single-Use Grader (`240` Hidden VM Tests per Arm x 5 Arms)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct TaskGradeRow {
    cohort_index: usize,
    is_tier2: bool,
    all_hidden_passed: bool,
    hidden_vm_outcomes: Vec<bool>,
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
        for (&co, &bo) in cr
            .hidden_vm_outcomes
            .iter()
            .zip(br.hidden_vm_outcomes.iter())
        {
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
        JsonValue::Uint(counts.candidate_accepted() as u64),
    );
    m.insert(
        "baseline_passed".into(),
        JsonValue::Uint(counts.baseline_accepted() as u64),
    );
    m.insert(
        "candidate_only_win".into(),
        JsonValue::Uint(counts.candidate_only_win as u64),
    );
    m.insert(
        "baseline_only_win".into(),
        JsonValue::Uint(counts.baseline_only_win as u64),
    );
    m.insert("net_gains".into(), JsonValue::Int(counts.net_gains()));
    m.insert("mcnemar_p_one_sided".into(), JsonValue::Float(p1));
    m.insert("mcnemar_p_two_sided".into(), JsonValue::Float(p2));
    JsonValue::Object(m)
}

pub fn grade_stacked_egglog_rsi_submission(
    manifest: &StackedEgglogRsiManifest,
    sealed: &[SealedR1Contract],
    submission: &StackedEgglogRsiSubmission,
    submission_sha256: &str,
    ledger: &LockboxLedger,
    consumed_at: &str,
) -> Result<GradedStackedEgglogRsiBundle, String> {
    if submission.lockbox_id != manifest.lockbox_id {
        return Err(format!(
            "submission lockbox_id `{}` != manifest `{}`",
            submission.lockbox_id, manifest.lockbox_id
        ));
    }
    if ledger.is_consumed(&manifest.lockbox_id) {
        return Err(format!(
            "lockbox `{}` has already been consumed; single-use replay refused",
            manifest.lockbox_id
        ));
    }
    if sealed.len() != manifest.total_episodes {
        return Err(format!(
            "sealed contracts count {} != manifest total_episodes {}",
            sealed.len(),
            manifest.total_episodes
        ));
    }

    let contract_map: BTreeMap<&str, &SealedR1Contract> =
        sealed.iter().map(|c| (c.task_id.as_str(), c)).collect();

    // Verify all 5 required arms are present with zero duplicates
    let mut seen_arms = BTreeSet::new();
    for arm in &submission.arms {
        if !seen_arms.insert(arm.arm_id.as_str()) {
            return Err(format!("duplicate arm `{}` in submission", arm.arm_id));
        }
    }
    for req in REQUIRED_ARM_IDS {
        if !seen_arms.contains(req) {
            return Err(format!("missing required arm `{req}` in submission"));
        }
    }

    #[derive(Default)]
    struct FamAcc {
        tier: String,
        passed: usize,
        total: usize,
        hidden_passed: usize,
        hidden_total: usize,
        target_passed: usize,
        qwen3_escalations: usize,
        wall_ms: f64,
    }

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
        let mut seen_tasks = BTreeSet::new();
        let mut ordered_rows: Vec<(String, TaskGradeRow)> = Vec::with_capacity(sealed.len());
        let mut per_family: BTreeMap<&str, FamAcc> = BTreeMap::new();

        let mut passed = 0usize;
        let mut target_passed = 0usize;
        let mut tier1_passed = 0usize;
        let mut tier2_passed = 0usize;
        let mut hidden_passed = 0usize;
        let mut hidden_total = 0usize;
        let mut parse_ok_count = 0usize;
        let mut forged = 0usize;
        let mut wall_ms = 0.0_f64;
        let mut llm_calls = 0usize;
        let mut qwen3_escalations = 0usize;
        let mut bc_raw_sum = 0usize;
        let mut bc_opt_sum = 0usize;

        for r in &arm.responses {
            if !seen_tasks.insert(r.task_id.as_str()) {
                return Err(format!(
                    "arm `{}` has duplicate task_id `{}`",
                    arm.arm_id, r.task_id
                ));
            }
            let c = contract_map
                .get(r.task_id.as_str())
                .ok_or_else(|| format!("unknown task_id `{}`", r.task_id))?;

            wall_ms += r.wall_ms;
            llm_calls += r.llm_calls;
            if r.qwen3_escalated {
                qwen3_escalations += 1;
            }
            bc_raw_sum += r.egglog_raw_bc_instrs;
            bc_opt_sum += r.egglog_opt_bc_instrs;

            let mut h_outcomes = vec![false; c.hidden_vm_tests.len()];
            let mut task_target_ok = false;
            if let Ok(prog) = parse_dsl_program(&r.dsl_source, &c.param_names) {
                parse_ok_count += 1;
                for (hi, ht) in c.hidden_vm_tests.iter().enumerate() {
                    if let Ok(got) = execute_dsl_program(&prog, &ht.args) {
                        if got == ht.expected {
                            h_outcomes[hi] = true;
                        }
                    }
                }
                if let Ok(got_t) = execute_dsl_program(&prog, &c.target_args) {
                    if got_t == c.expected_answer {
                        task_target_ok = true;
                    }
                }
            }
            let task_h_pass = h_outcomes.iter().filter(|&&b| b).count();
            let all_h_ok = task_h_pass == c.hidden_vm_tests.len() && task_target_ok;

            if r.claimed_pass && !all_h_ok {
                forged += 1;
            }
            if all_h_ok {
                passed += 1;
                if c.tier == TIER_1 {
                    tier1_passed += 1;
                } else {
                    tier2_passed += 1;
                }
            }
            if task_target_ok {
                target_passed += 1;
            }
            hidden_passed += task_h_pass;
            hidden_total += c.hidden_vm_tests.len();

            let fa = per_family.entry(c.family.as_str()).or_default();
            fa.tier = c.tier.clone();
            fa.total += 1;
            if all_h_ok {
                fa.passed += 1;
            }
            if task_target_ok {
                fa.target_passed += 1;
            }
            fa.hidden_passed += task_h_pass;
            fa.hidden_total += c.hidden_vm_tests.len();
            if r.qwen3_escalated {
                fa.qwen3_escalations += 1;
            }
            fa.wall_ms += r.wall_ms;

            ordered_rows.push((
                r.task_id.clone(),
                TaskGradeRow {
                    cohort_index: c.cohort_index,
                    is_tier2: c.tier == TIER_2,
                    all_hidden_passed: all_h_ok,
                    hidden_vm_outcomes: h_outcomes,
                },
            ));
        }

        ordered_rows.sort_by(|a, b| a.0.cmp(&b.0));
        total_forged_claims_all_arms += forged;
        arm_rows.insert(
            arm.arm_id.clone(),
            ordered_rows.into_iter().map(|(_, row)| row).collect(),
        );

        let mut family_rows = Vec::with_capacity(ALL_FAMILIES.len());
        for fam in ALL_FAMILIES {
            if let Some(acc) = per_family.get(fam) {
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

    // Required paired comparisons:
    // 1. Gen-1 vs Gen-0
    // 2. Gen-2 vs Gen-1
    // 3. Gen-2 vs Gen-0
    // 4. Gen-2 vs Gen-2 1-form ablation
    // 5. Gen-2 Quad-Hybrid vs Gen-0
    // 6. Gen-2 Quad-Hybrid vs Gen-2
    let pair_specs: [(&str, &str, &str); 6] = [
        ("gen1_vs_gen0", ARM_GEN1_EGGLOG_M3_E1, ARM_GEN0_FROZEN_24L),
        (
            "gen2_vs_gen1",
            ARM_GEN2_STACKED_EGGLOG_M3_E2,
            ARM_GEN1_EGGLOG_M3_E1,
        ),
        (
            "gen2_vs_gen0",
            ARM_GEN2_STACKED_EGGLOG_M3_E2,
            ARM_GEN0_FROZEN_24L,
        ),
        (
            "gen2_vs_gen2_1form_ablation",
            ARM_GEN2_STACKED_EGGLOG_M3_E2,
            ARM_GEN2_1FORM_ABLATION,
        ),
        (
            "gen2_quad_hybrid_vs_gen0",
            ARM_GEN2_QUAD_HYBRID_QWEN3,
            ARM_GEN0_FROZEN_24L,
        ),
        (
            "gen2_quad_hybrid_vs_gen2",
            ARM_GEN2_QUAD_HYBRID_QWEN3,
            ARM_GEN2_STACKED_EGGLOG_M3_E2,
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
    let p_g0 = get_arm_passed(ARM_GEN0_FROZEN_24L);
    let p_g1 = get_arm_passed(ARM_GEN1_EGGLOG_M3_E1);
    let p_g2 = get_arm_passed(ARM_GEN2_STACKED_EGGLOG_M3_E2);
    let p_ab = get_arm_passed(ARM_GEN2_1FORM_ABLATION);
    let p_qh = get_arm_passed(ARM_GEN2_QUAD_HYBRID_QWEN3);

    let mut verdict_obj = BTreeMap::new();
    verdict_obj.insert(
        "schema_version".into(),
        JsonValue::String(STACKED_EGGLOG_RSI_VERDICT_SCHEMA.into()),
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
        JsonValue::String(STACKED_EGGLOG_RSI_RECEIPT_SCHEMA.into()),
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
         - Decision: **{}** (`monotone_gen0_lt_gen1_lt_gen2 = {}`)\n\
         - Trajectory (`48` blind tasks, `240` hidden VM tests): Gen-0=`{}/48` -> Gen-1=`{}/48` (net `{:+}`, p1=`{:.3e}`) -> Gen-2=`{}/48` (vs Gen-1 net `{:+}`, p1=`{:.3e}`; vs Gen-0 net `{:+}`, `{}/4` pos cohorts, p1=`{:.3e}`)\n\
         - Ablation & Quad-Hybrid: Gen-2 1-form=`{}/48`, Gen-2 Quad-Hybrid (`Qwen3-8B`)=`{}/48`\n\
         - Forged claims (all arms): `{}` | Models: `{}`, `{}` on `{}`\n",
        manifest.lockbox_id,
        decision,
        monotone_gen0_lt_gen1_lt_gen2,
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

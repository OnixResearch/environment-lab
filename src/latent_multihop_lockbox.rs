//! Independent single-use blind external lockbox (`envlab-latent-multihop-lockbox-v1`) for
//! evaluating Wave Z7 3-Agent Multi-Hop Zero-Label Latent Telepathy (`A -> B -> C`) vs
//! Solo, Norm-Matched Placebo, Zero-Shot English Text, and Fair 2-Shot Structured `key=val` Text,
//! plus Hop-2 INT8 (`256 B`) vs FP16 (`512 B`) wire quantization and dual-hop counterfactual swaps.
//!
//! Pure Rust, zero external dependencies, `#![forbid(unsafe_code)]` (crate-wide).
//!
//! Lockbox structure (`4` cohorts x `8` tasks = `32` strictly stripped blind tasks, `160` hidden VM tests):
//! - `4` multi-step pure-Rust integer DSL families x `8` instances (`2` per family per cohort,
//!   deterministically shuffled per cohort), `100%` disjoint from Wave Z6's `eval_suite_sha256`
//!   (`c4827b90a0f89db56f2b75ef49a62f83e82df0f9cc8055d792660fe83118155e`) AND structurally `0%`
//!   4-tuple overlap with Wave Z7's even-parity synthetic DEV split (all 32 blind lockbox tuples
//!   strictly satisfy odd parity `(i0 + i1 + i2 + i3) % 2 == 1`, and their Hop-A / Hop-B
//!   counterfactual hybrid tuples also strictly satisfy odd parity!).
//! - Public pack (`public_tasks.json`) exposes ONLY:
//!   `task_id`, `cohort_index`, `episode_index`, `policy_id`, `param_names`, `dossier_a`,
//!   `dossier_b`, `task_rule_c`, `cf_partner_a_task_id`, `cf_partner_b_task_id`, and `expected: {}`.
//!   ZERO ground-truth tuples, ZERO family names, ZERO hidden tests, ZERO reference programs!
//! - Independent pure-Rust sandboxed DSL parser + bounded integer VM executes every submitted
//!   `fn solve(p0, p1) { ... }` program on all `5` hidden VM tests per task (`160` hidden tests
//!   per arm x `8` arms = `1,280` hidden VM test executions), verifying exact original pass rates,
//!   dual-hop counterfactual flip rates, exact 1-sided within-cohort stratified permutation &
//!   McNemar p-values, signed receipt/verdict digests, and strict single-use `rc = 1` replay refusal.

use crate::json::{parse_bounded_bytes, JsonValue, ParseLimits};
use crate::json::{req_bool, req_i64, req_nonneg_f64, req_str, req_u64, req_usize};
use crate::rsi::{LockboxConsumptionReceipt, LockboxLedger};
use crate::sha256::sha256_hex;
use crate::stats::{
    binom_upper_tail_half, evaluate_paired_cohorts, stratified_exact_convolution,
    CohortPairedSummary, PairedCounts,
};
use std::collections::{BTreeMap, BTreeSet};

pub const LATENT_MULTIHOP_LOCKBOX_ID: &str = "envlab-latent-multihop-lockbox-v1";
pub const LATENT_MULTIHOP_LOCKBOX_ID_V2: &str = "envlab-latent-multihop-lockbox-v2";
pub const LATENT_MULTIHOP_LOCKBOX_ID_V3: &str = "envlab-latent-multihop-lockbox-v3";
pub const LATENT_MULTIHOP_MANIFEST_SCHEMA: &str = "environment-lab.latent-multihop-manifest.v1";
pub const LATENT_MULTIHOP_PUBLIC_SCHEMA: &str = "environment-lab.latent-multihop-public-tasks.v1";
pub const LATENT_MULTIHOP_SEALED_SCHEMA: &str =
    "environment-lab.latent-multihop-sealed-contracts.v1";
pub const LATENT_MULTIHOP_EXPORT_RECEIPT_SCHEMA: &str =
    "environment-lab.latent-multihop-export-receipt.v1";
pub const LATENT_MULTIHOP_SUBMISSION_SCHEMA: &str = "environment-lab.latent-multihop-submission.v1";
pub const LATENT_MULTIHOP_VERDICT_SCHEMA: &str = "environment-lab.latent-multihop-verdict.v1";
pub const LATENT_MULTIHOP_RECEIPT_SCHEMA: &str = "environment-lab.latent-multihop-receipt.v1";

pub const WAVE_Z6_EVAL_SUITE_SHA256: &str =
    "c4827b90a0f89db56f2b75ef49a62f83e82df0f9cc8055d792660fe83118155e";
pub const WAVE_Z7_V1_EVAL_SUITE_SHA256: &str =
    "faf1c5265c015c89e59123c7c67def12ffe487ab55a2f816de6cf1cd6da61ef0";
pub const WAVE_Z10_V2_EVAL_SUITE_SHA256: &str =
    "cbe649e125b50e7876c119f9143191139233a6ebb7c36dbc5a862289affb8e77";

pub const COHORT_COUNT: usize = 4;
pub const EPISODES_PER_COHORT: usize = 8;
pub const TOTAL_EPISODES: usize = COHORT_COUNT * EPISODES_PER_COHORT; // 32
pub const HIDDEN_TESTS_PER_TASK: usize = 5;
pub const TOTAL_HIDDEN_TESTS: usize = TOTAL_EPISODES * HIDDEN_TESTS_PER_TASK; // 160
pub const LOCKBOX_SEED_V1: u64 = 0xE17B_2026_1128_7701;
pub const LOCKBOX_SEED_V2: u64 = 0xE17B_2026_1128_7702;
pub const LOCKBOX_SEED_V3: u64 = 0xE17B_2026_1128_7703;

pub const FAMILY_PIECEWISE_TARIFF: &str = "piecewise_tariff_clamp";
pub const FAMILY_LOOPED_LEDGER: &str = "looped_batch_ledger";
pub const FAMILY_TIERED_QUOTA: &str = "tiered_dispatch_quota";
pub const FAMILY_ITERATIVE_DECAY: &str = "iterative_decay_reserve";

pub const ALL_FAMILIES: [&str; 4] = [
    FAMILY_PIECEWISE_TARIFF,
    FAMILY_LOOPED_LEDGER,
    FAMILY_TIERED_QUOTA,
    FAMILY_ITERATIVE_DECAY,
];

pub const ARM_SOLO_NO_COMM: &str = "solo_no_comm";
pub const ARM_PLACEBO_ANCHORS: &str = "placebo_anchors";
pub const ARM_TEXT_ZEROSHOT_32TOK: &str = "text_zeroshot_32tok";
pub const ARM_TEXT_FEWSHOT_STRUCTURED_32TOK: &str = "text_fewshot_structured_32tok";
pub const ARM_LATENT_RELAY_INT8_256B: &str = "latent_relay_int8_256b";
pub const ARM_LATENT_RELAY_FP16_512B: &str = "latent_relay_fp16_512b";
pub const ARM_LATENT_RELAY_CF_HOP_A: &str = "latent_relay_cf_hop_a";
pub const ARM_LATENT_RELAY_CF_HOP_B: &str = "latent_relay_cf_hop_b";

pub const ARM_Z10_LATENT_Z8_FROZEN_24L_256B: &str = "latent_z8_frozen_24l_256b";
pub const ARM_Z10_LATENT_EGGLOG_M3_SLEEP_26L_256B: &str = "latent_z10_egglog_m3_sleep_26l_256b";
pub const ARM_Z10_LATENT_CF_HOP_A: &str = "latent_z10_cf_hop_a";
pub const ARM_Z10_LATENT_CF_HOP_B: &str = "latent_z10_cf_hop_b";

pub const ARM_Z11_LATENT_UNPINNED_ALPHA_CTRL_24L_256B: &str =
    "latent_z11_unpinned_alpha_ctrl_24l_256b";
pub const ARM_Z11_LATENT_HARDPINNED_24L_256B: &str = "latent_z11_hardpinned_24l_256b";
pub const ARM_Z11_LATENT_HARDPINNED_SLEEP_26L_256B: &str = "latent_z11_hardpinned_sleep_26l_256b";
pub const ARM_Z11_LATENT_CF_HOP_A: &str = "latent_z11_cf_hop_a";
pub const ARM_Z11_LATENT_CF_HOP_B: &str = "latent_z11_cf_hop_b";

pub const REQUIRED_ARM_IDS: [&str; 8] = [
    ARM_SOLO_NO_COMM,
    ARM_PLACEBO_ANCHORS,
    ARM_TEXT_ZEROSHOT_32TOK,
    ARM_TEXT_FEWSHOT_STRUCTURED_32TOK,
    ARM_LATENT_RELAY_INT8_256B,
    ARM_LATENT_RELAY_FP16_512B,
    ARM_LATENT_RELAY_CF_HOP_A,
    ARM_LATENT_RELAY_CF_HOP_B,
];

pub const REQUIRED_ARM_IDS_V2: [&str; 8] = [
    ARM_SOLO_NO_COMM,
    ARM_PLACEBO_ANCHORS,
    ARM_TEXT_ZEROSHOT_32TOK,
    ARM_TEXT_FEWSHOT_STRUCTURED_32TOK,
    ARM_Z10_LATENT_Z8_FROZEN_24L_256B,
    ARM_Z10_LATENT_EGGLOG_M3_SLEEP_26L_256B,
    ARM_Z10_LATENT_CF_HOP_A,
    ARM_Z10_LATENT_CF_HOP_B,
];

pub const REQUIRED_ARM_IDS_V3: [&str; 8] = [
    ARM_SOLO_NO_COMM,
    ARM_PLACEBO_ANCHORS,
    ARM_TEXT_ZEROSHOT_32TOK,
    ARM_TEXT_FEWSHOT_STRUCTURED_32TOK,
    ARM_Z11_LATENT_HARDPINNED_24L_256B,
    ARM_Z11_LATENT_HARDPINNED_SLEEP_26L_256B,
    ARM_Z11_LATENT_CF_HOP_A,
    ARM_Z11_LATENT_CF_HOP_B,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockboxVersion {
    V1,
    V2,
    V3,
}

pub fn lockbox_version(lockbox_id: &str) -> LockboxVersion {
    if lockbox_id == LATENT_MULTIHOP_LOCKBOX_ID_V3 || lockbox_id.ends_with("-v3") {
        LockboxVersion::V3
    } else if lockbox_id == LATENT_MULTIHOP_LOCKBOX_ID_V2 || lockbox_id.ends_with("-v2") {
        LockboxVersion::V2
    } else {
        LockboxVersion::V1
    }
}

pub fn is_v2_lockbox_id(lockbox_id: &str) -> bool {
    lockbox_version(lockbox_id) == LockboxVersion::V2
}

pub fn is_v3_lockbox_id(lockbox_id: &str) -> bool {
    lockbox_version(lockbox_id) == LockboxVersion::V3
}

/// Operational parameter value table (single native tokens in RWKV7-G1j World tokenizer).
pub const PARAM_VALUES: [[i64; 4]; 4] = [
    [3, 5, 7, 9],     // rate
    [12, 18, 24, 36], // fee
    [50, 60, 75, 90], // cap
    [2, 4, 6, 8],     // div
];

/// Brand-new lockbox-only metadata pools (0% overlap with Z6 or Z7 DEV pools).
const LOCKBOX_DESKS: [&str; 4] = ["LYNX", "ORION", "PULSE", "VEGA"];
const LOCKBOX_SHIFTS: [&str; 4] = ["L1", "L2", "L3", "L4"];

/// Brand-new v2 lockbox-only metadata pools (0% overlap with v1, Z6, Z7, or Z8 pools).
const LOCKBOX_DESKS_V2: [&str; 4] = ["CYGNUS", "DRACO", "HYDRA", "NOVA"];
const LOCKBOX_SHIFTS_V2: [&str; 4] = ["M1", "M2", "M3", "M4"];

/// Brand-new v3 lockbox-only metadata pools (0% overlap with v1, v2, Z6, Z7, Z8, or Z10 pools).
const LOCKBOX_DESKS_V3: [&str; 4] = ["AQUILA", "CORVUS", "PHOENIX", "SIRIUS"];
const LOCKBOX_SHIFTS_V3: [&str; 4] = ["N1", "N2", "N3", "N4"];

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

    fn next_usize(&mut self, bound: usize) -> usize {
        if bound <= 1 {
            0
        } else {
            (self.next_u64() as usize) % bound
        }
    }

    fn shuffle<T>(&mut self, xs: &mut [T]) {
        for i in (1..xs.len()).rev() {
            let j = self.next_usize(i + 1);
            xs.swap(i, j);
        }
    }
}

// ---------------------------------------------------------------------------
// Independent Pure-Rust Sandboxed DSL Parser + Bounded Integer VM
// ---------------------------------------------------------------------------

const MAX_DSL_STMTS: usize = 64;
const MAX_DSL_EXPR_DEPTH: usize = 24;
const MAX_DSL_LOOP_ITERS: i64 = 256;
const MAX_DSL_FUEL: usize = 4_096;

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
    LParen,
    RParen,
    LBrace,
    RBrace,
    Comma,
    Colon,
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
    Semi,
    Newline,
}

fn tokenize_dsl(src: &str) -> Result<Vec<Tok>, String> {
    if src.len() > 16_384 {
        return Err("DSL source exceeds 16 KiB limit".into());
    }
    let bytes = src.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\n' {
            if !matches!(out.last(), Some(Tok::Newline)) {
                out.push(Tok::Newline);
            }
            i += 1;
            continue;
        }
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'#' || (b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/') {
            if b == b'/' && matches!(out.last(), Some(Tok::Ident(_) | Tok::Int(_) | Tok::RParen)) {
                out.push(Tok::Slash);
                i += 2;
                continue;
            }
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b.is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            let v = src[start..i]
                .parse::<i64>()
                .map_err(|_| format!("integer literal out of range: {}", &src[start..i]))?;
            out.push(Tok::Int(v));
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            out.push(Tok::Ident(src[start..i].to_string()));
            continue;
        }
        match b {
            b'+' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'=' {
                    out.push(Tok::PlusEq);
                    i += 2;
                } else {
                    out.push(Tok::Plus);
                    i += 1;
                }
            }
            b'-' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'=' {
                    out.push(Tok::MinusEq);
                    i += 2;
                } else {
                    out.push(Tok::Minus);
                    i += 1;
                }
            }
            b'*' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'=' {
                    out.push(Tok::StarEq);
                    i += 2;
                } else {
                    out.push(Tok::Star);
                    i += 1;
                }
            }
            b'/' => {
                out.push(Tok::Slash);
                i += 1;
            }
            b'%' => {
                out.push(Tok::Percent);
                i += 1;
            }
            b'.' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'.' {
                    if i + 2 < bytes.len() && bytes[i + 2] == b'=' {
                        out.push(Tok::DotDotEq);
                        i += 3;
                    } else {
                        out.push(Tok::DotDot);
                        i += 2;
                    }
                } else {
                    return Err("unexpected '.'".into());
                }
            }
            b'(' => {
                out.push(Tok::LParen);
                i += 1;
            }
            b')' => {
                out.push(Tok::RParen);
                i += 1;
            }
            b'{' => {
                out.push(Tok::LBrace);
                i += 1;
            }
            b'}' => {
                out.push(Tok::RBrace);
                i += 1;
            }
            b',' => {
                out.push(Tok::Comma);
                i += 1;
            }
            b';' => {
                out.push(Tok::Semi);
                i += 1;
            }
            b':' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'=' {
                    out.push(Tok::Eq);
                    i += 2;
                } else {
                    out.push(Tok::Colon);
                    i += 1;
                }
            }
            b'=' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'=' {
                    out.push(Tok::EqEq);
                    i += 2;
                } else {
                    out.push(Tok::Eq);
                    i += 1;
                }
            }
            b'!' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'=' {
                    out.push(Tok::Neq);
                    i += 2;
                } else {
                    out.push(Tok::Bang);
                    i += 1;
                }
            }
            b'&' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'&' {
                    out.push(Tok::AndAnd);
                    i += 2;
                } else {
                    return Err("unexpected '&'".into());
                }
            }
            b'|' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'|' {
                    out.push(Tok::OrOr);
                    i += 2;
                } else {
                    return Err("unexpected '|'".into());
                }
            }
            b'<' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'=' {
                    out.push(Tok::Le);
                    i += 2;
                } else {
                    out.push(Tok::Lt);
                    i += 1;
                }
            }
            b'>' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'=' {
                    out.push(Tok::Ge);
                    i += 2;
                } else {
                    out.push(Tok::Gt);
                    i += 1;
                }
            }
            other => return Err(format!("unexpected character `{}`", other as char)),
        }
    }
    Ok(out)
}

#[derive(Clone, Debug)]
enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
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
enum UnOp {
    Neg,
    Not,
}

#[derive(Clone, Debug)]
enum Expr {
    Int(i64),
    Var(String),
    Unary(UnOp, Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
}

#[derive(Clone, Debug)]
enum Stmt {
    Assign(String, Expr),
    If {
        cond: Expr,
        then_body: Vec<Stmt>,
        else_body: Vec<Stmt>,
    },
    For {
        var: String,
        start: Expr,
        end: Expr,
        inclusive: bool,
        body: Vec<Stmt>,
    },
    Return(Expr),
}

#[derive(Clone, Debug)]
pub struct ParsedDslProgram {
    pub params: Vec<String>,
    stmts: Vec<Stmt>,
}

struct DslParser {
    toks: Vec<Tok>,
    pos: usize,
    stmt_count: usize,
}

impl DslParser {
    fn new(toks: Vec<Tok>) -> Self {
        Self {
            toks,
            pos: 0,
            stmt_count: 0,
        }
    }

    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn bump(&mut self) -> Option<Tok> {
        if self.pos < self.toks.len() {
            let t = self.toks[self.pos].clone();
            self.pos += 1;
            Some(t)
        } else {
            None
        }
    }

    fn skip_seps(&mut self) {
        while matches!(self.peek(), Some(Tok::Newline | Tok::Semi)) {
            self.pos += 1;
        }
    }

    fn skip_newlines(&mut self) {
        while matches!(self.peek(), Some(Tok::Newline)) {
            self.pos += 1;
        }
    }

    fn expect_ident_eq(&mut self, expected: &str) -> Result<(), String> {
        match self.bump() {
            Some(Tok::Ident(s)) if s == expected => Ok(()),
            other => Err(format!("expected `{expected}`, got `{other:?}`")),
        }
    }

    fn expect_ident(&mut self) -> Result<String, String> {
        match self.bump() {
            Some(Tok::Ident(s)) => Ok(s),
            other => Err(format!("expected identifier, got `{other:?}`")),
        }
    }

    fn expect_tok(&mut self, expected: Tok) -> Result<(), String> {
        match self.bump() {
            Some(t) if t == expected => Ok(()),
            other => Err(format!("expected `{expected:?}`, got `{other:?}`")),
        }
    }

    fn parse_program(&mut self, expected_params: &[String]) -> Result<ParsedDslProgram, String> {
        self.skip_seps();
        let params = if matches!(self.peek(), Some(Tok::Ident(s)) if s == "fn") {
            self.bump();
            let _fn_name = self.expect_ident()?;
            self.expect_tok(Tok::LParen)?;
            let mut ps = Vec::new();
            while !matches!(self.peek(), Some(Tok::RParen) | None) {
                let name = self.expect_ident()?;
                // Ignore optional `: i64` type annotation
                if matches!(self.peek(), Some(Tok::Colon)) {
                    self.bump();
                    let _ty = self.expect_ident()?;
                }
                ps.push(name);
                if matches!(self.peek(), Some(Tok::Comma)) {
                    self.bump();
                } else {
                    break;
                }
            }
            self.expect_tok(Tok::RParen)?;
            // Ignore optional `-> i64`
            if matches!(self.peek(), Some(Tok::Minus)) {
                self.bump();
                if matches!(self.peek(), Some(Tok::Gt)) {
                    self.bump();
                    let _ret = self.expect_ident()?;
                }
            }
            self.skip_newlines();
            self.expect_tok(Tok::LBrace)?;
            let body = self.parse_block()?;
            self.skip_seps();
            if ps != expected_params {
                return Err(format!(
                    "parameter list mismatch: got {:?}, expected {:?}",
                    ps, expected_params
                ));
            }
            return Ok(ParsedDslProgram {
                params: ps,
                stmts: body,
            });
        } else {
            expected_params.to_vec()
        };
        let mut stmts = Vec::new();
        self.skip_seps();
        while self.peek().is_some() {
            stmts.push(self.parse_stmt()?);
            self.skip_seps();
        }
        Ok(ParsedDslProgram { params, stmts })
    }

    fn parse_block(&mut self) -> Result<Vec<Stmt>, String> {
        let mut stmts = Vec::new();
        self.skip_seps();
        while !matches!(self.peek(), Some(Tok::RBrace) | None) {
            stmts.push(self.parse_stmt()?);
            self.skip_seps();
        }
        self.expect_tok(Tok::RBrace)?;
        Ok(stmts)
    }

    fn parse_stmt(&mut self) -> Result<Stmt, String> {
        self.stmt_count += 1;
        if self.stmt_count > MAX_DSL_STMTS {
            return Err("DSL exceeds maximum statement count".into());
        }
        self.skip_seps();
        match self.peek() {
            Some(Tok::Ident(s)) if s == "return" => {
                self.bump();
                let e = self.parse_expr(0)?;
                Ok(Stmt::Return(e))
            }
            Some(Tok::Ident(s)) if s == "if" => self.parse_if(),
            Some(Tok::Ident(s)) if s == "for" => self.parse_for(),
            Some(Tok::Ident(s)) if s == "let" => {
                self.bump();
                if matches!(self.peek(), Some(Tok::Ident(m)) if m == "mut") {
                    self.bump();
                }
                let var = self.expect_ident()?;
                if matches!(self.peek(), Some(Tok::Colon)) {
                    self.bump();
                    let _ty = self.expect_ident()?;
                }
                self.expect_tok(Tok::Eq)?;
                let e = self.parse_expr(0)?;
                Ok(Stmt::Assign(var, e))
            }
            Some(Tok::Ident(_)) => {
                // Check for assignment or compound assignment vs bare return expression
                let save = self.pos;
                let name = self.expect_ident()?;
                match self.peek() {
                    Some(Tok::Eq) => {
                        self.bump();
                        let e = self.parse_expr(0)?;
                        Ok(Stmt::Assign(name, e))
                    }
                    Some(Tok::PlusEq) => {
                        self.bump();
                        let rhs = self.parse_expr(0)?;
                        Ok(Stmt::Assign(
                            name.clone(),
                            Expr::Binary(BinOp::Add, Box::new(Expr::Var(name)), Box::new(rhs)),
                        ))
                    }
                    Some(Tok::MinusEq) => {
                        self.bump();
                        let rhs = self.parse_expr(0)?;
                        Ok(Stmt::Assign(
                            name.clone(),
                            Expr::Binary(BinOp::Sub, Box::new(Expr::Var(name)), Box::new(rhs)),
                        ))
                    }
                    Some(Tok::StarEq) => {
                        self.bump();
                        let rhs = self.parse_expr(0)?;
                        Ok(Stmt::Assign(
                            name.clone(),
                            Expr::Binary(BinOp::Mul, Box::new(Expr::Var(name)), Box::new(rhs)),
                        ))
                    }
                    _ => {
                        self.pos = save;
                        let e = self.parse_expr(0)?;
                        Ok(Stmt::Return(e))
                    }
                }
            }
            _ => {
                let e = self.parse_expr(0)?;
                Ok(Stmt::Return(e))
            }
        }
    }

    fn parse_if(&mut self) -> Result<Stmt, String> {
        self.expect_ident_eq("if")?;
        let cond = self.parse_expr(0)?;
        self.skip_newlines();
        self.expect_tok(Tok::LBrace)?;
        let then_body = self.parse_block()?;
        self.skip_newlines();
        let else_body = if matches!(self.peek(), Some(Tok::Ident(s)) if s == "else") {
            self.bump();
            self.skip_newlines();
            if matches!(self.peek(), Some(Tok::Ident(s)) if s == "if") {
                vec![self.parse_if()?]
            } else {
                self.expect_tok(Tok::LBrace)?;
                self.parse_block()?
            }
        } else {
            Vec::new()
        };
        Ok(Stmt::If {
            cond,
            then_body,
            else_body,
        })
    }

    fn parse_for(&mut self) -> Result<Stmt, String> {
        self.expect_ident_eq("for")?;
        let var = self.expect_ident()?;
        self.expect_ident_eq("in")?;
        let start = self.parse_expr(0)?;
        let inclusive = match self.bump() {
            Some(Tok::DotDot) => false,
            Some(Tok::DotDotEq) => true,
            other => return Err(format!("expected `..` or `..=`, got `{other:?}`")),
        };
        let end = self.parse_expr(0)?;
        self.skip_newlines();
        self.expect_tok(Tok::LBrace)?;
        let body = self.parse_block()?;
        Ok(Stmt::For {
            var,
            start,
            end,
            inclusive,
            body,
        })
    }

    fn parse_expr(&mut self, depth: usize) -> Result<Expr, String> {
        if depth > MAX_DSL_EXPR_DEPTH {
            return Err("DSL expression depth limit exceeded".into());
        }
        self.parse_or(depth + 1)
    }

    fn parse_or(&mut self, depth: usize) -> Result<Expr, String> {
        let mut lhs = self.parse_and(depth)?;
        while matches!(self.peek(), Some(Tok::OrOr))
            || matches!(self.peek(), Some(Tok::Ident(s)) if s == "or")
        {
            self.bump();
            let rhs = self.parse_and(depth)?;
            lhs = Expr::Binary(BinOp::Or, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_and(&mut self, depth: usize) -> Result<Expr, String> {
        let mut lhs = self.parse_cmp(depth)?;
        while matches!(self.peek(), Some(Tok::AndAnd))
            || matches!(self.peek(), Some(Tok::Ident(s)) if s == "and")
        {
            self.bump();
            let rhs = self.parse_cmp(depth)?;
            lhs = Expr::Binary(BinOp::And, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_cmp(&mut self, depth: usize) -> Result<Expr, String> {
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
            self.bump();
            let rhs = self.parse_add(depth)?;
            lhs = Expr::Binary(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_add(&mut self, depth: usize) -> Result<Expr, String> {
        let mut lhs = self.parse_mul(depth)?;
        loop {
            let op = match self.peek() {
                Some(Tok::Plus) => BinOp::Add,
                Some(Tok::Minus) => BinOp::Sub,
                _ => break,
            };
            self.bump();
            let rhs = self.parse_mul(depth)?;
            lhs = Expr::Binary(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_mul(&mut self, depth: usize) -> Result<Expr, String> {
        let mut lhs = self.parse_unary(depth)?;
        loop {
            let op = match self.peek() {
                Some(Tok::Star) => BinOp::Mul,
                Some(Tok::Slash) => BinOp::Div,
                Some(Tok::Percent) => BinOp::Rem,
                _ => break,
            };
            self.bump();
            let rhs = self.parse_unary(depth)?;
            lhs = Expr::Binary(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self, depth: usize) -> Result<Expr, String> {
        if depth > MAX_DSL_EXPR_DEPTH {
            return Err("DSL expression depth limit exceeded".into());
        }
        match self.peek() {
            Some(Tok::Minus) => {
                self.bump();
                let inner = self.parse_unary(depth + 1)?;
                Ok(Expr::Unary(UnOp::Neg, Box::new(inner)))
            }
            Some(Tok::Bang) => {
                self.bump();
                let inner = self.parse_unary(depth + 1)?;
                Ok(Expr::Unary(UnOp::Not, Box::new(inner)))
            }
            Some(Tok::Ident(s)) if s == "not" => {
                self.bump();
                let inner = self.parse_unary(depth + 1)?;
                Ok(Expr::Unary(UnOp::Not, Box::new(inner)))
            }
            _ => self.parse_primary(depth + 1),
        }
    }

    fn parse_primary(&mut self, depth: usize) -> Result<Expr, String> {
        match self.bump() {
            Some(Tok::Int(v)) => Ok(Expr::Int(v)),
            Some(Tok::LParen) => {
                let e = self.parse_expr(depth)?;
                self.expect_tok(Tok::RParen)?;
                Ok(e)
            }
            Some(Tok::Ident(name)) => {
                if matches!(self.peek(), Some(Tok::LParen)) {
                    self.bump();
                    let mut args = Vec::new();
                    while !matches!(self.peek(), Some(Tok::RParen) | None) {
                        args.push(self.parse_expr(depth)?);
                        if matches!(self.peek(), Some(Tok::Comma)) {
                            self.bump();
                        } else {
                            break;
                        }
                    }
                    self.expect_tok(Tok::RParen)?;
                    Ok(Expr::Call(name, args))
                } else {
                    Ok(Expr::Var(name))
                }
            }
            other => Err(format!("unexpected token in expression: `{other:?}`")),
        }
    }
}

pub fn parse_dsl_program(
    src: &str,
    expected_params: &[String],
) -> Result<ParsedDslProgram, String> {
    let toks = tokenize_dsl(src)?;
    if toks.is_empty() {
        return Err("empty DSL program".into());
    }
    let mut parser = DslParser::new(toks);
    let prog = parser.parse_program(expected_params)?;
    if prog.stmts.is_empty() {
        return Err("DSL program has empty body".into());
    }
    Ok(prog)
}

struct VmState {
    env: BTreeMap<String, i64>,
    fuel: usize,
}

impl VmState {
    fn tick(&mut self) -> Result<(), String> {
        if self.fuel == 0 {
            return Err("VM fuel exhausted".into());
        }
        self.fuel -= 1;
        Ok(())
    }

    fn eval_expr(&mut self, expr: &Expr) -> Result<i64, String> {
        self.tick()?;
        match expr {
            Expr::Int(v) => Ok(*v),
            Expr::Var(name) => self
                .env
                .get(name)
                .copied()
                .ok_or_else(|| format!("undefined variable `{name}`")),
            Expr::Unary(op, inner) => {
                let v = self.eval_expr(inner)?;
                match op {
                    UnOp::Neg => v
                        .checked_neg()
                        .ok_or_else(|| "integer overflow in neg".into()),
                    UnOp::Not => Ok(if v == 0 { 1 } else { 0 }),
                }
            }
            Expr::Binary(op, lhs, rhs) => {
                let a = self.eval_expr(lhs)?;
                let b = self.eval_expr(rhs)?;
                match op {
                    BinOp::Add => a
                        .checked_add(b)
                        .ok_or_else(|| "integer overflow in add".into()),
                    BinOp::Sub => a
                        .checked_sub(b)
                        .ok_or_else(|| "integer overflow in sub".into()),
                    BinOp::Mul => a
                        .checked_mul(b)
                        .ok_or_else(|| "integer overflow in mul".into()),
                    BinOp::Div => {
                        if b == 0 {
                            Err("division by zero".into())
                        } else {
                            a.checked_div(b)
                                .ok_or_else(|| "integer overflow in div".into())
                        }
                    }
                    BinOp::Rem => {
                        if b == 0 {
                            Err("remainder by zero".into())
                        } else {
                            a.checked_rem(b)
                                .ok_or_else(|| "integer overflow in rem".into())
                        }
                    }
                    BinOp::Eq => Ok(if a == b { 1 } else { 0 }),
                    BinOp::Neq => Ok(if a != b { 1 } else { 0 }),
                    BinOp::Lt => Ok(if a < b { 1 } else { 0 }),
                    BinOp::Le => Ok(if a <= b { 1 } else { 0 }),
                    BinOp::Gt => Ok(if a > b { 1 } else { 0 }),
                    BinOp::Ge => Ok(if a >= b { 1 } else { 0 }),
                    BinOp::And => Ok(if a != 0 && b != 0 { 1 } else { 0 }),
                    BinOp::Or => Ok(if a != 0 || b != 0 { 1 } else { 0 }),
                }
            }
            Expr::Call(name, args) => match name.as_str() {
                "min" if args.len() == 2 => {
                    let a = self.eval_expr(&args[0])?;
                    let b = self.eval_expr(&args[1])?;
                    Ok(a.min(b))
                }
                "max" if args.len() == 2 => {
                    let a = self.eval_expr(&args[0])?;
                    let b = self.eval_expr(&args[1])?;
                    Ok(a.max(b))
                }
                "abs" if args.len() == 1 => {
                    let a = self.eval_expr(&args[0])?;
                    a.checked_abs()
                        .ok_or_else(|| "integer overflow in abs".into())
                }
                "clamp" if args.len() == 3 => {
                    let x = self.eval_expr(&args[0])?;
                    let lo = self.eval_expr(&args[1])?;
                    let hi = self.eval_expr(&args[2])?;
                    if lo > hi {
                        return Err("clamp lo > hi".into());
                    }
                    Ok(x.clamp(lo, hi))
                }
                _ => Err(format!(
                    "unsupported builtin `{name}` with {} args",
                    args.len()
                )),
            },
        }
    }

    fn exec_block(&mut self, stmts: &[Stmt]) -> Result<Option<i64>, String> {
        for stmt in stmts {
            self.tick()?;
            match stmt {
                Stmt::Assign(var, expr) => {
                    let v = self.eval_expr(expr)?;
                    self.env.insert(var.clone(), v);
                }
                Stmt::If {
                    cond,
                    then_body,
                    else_body,
                } => {
                    let c = self.eval_expr(cond)?;
                    let branch = if c != 0 { then_body } else { else_body };
                    if let Some(ret) = self.exec_block(branch)? {
                        return Ok(Some(ret));
                    }
                }
                Stmt::For {
                    var,
                    start,
                    end,
                    inclusive,
                    body,
                } => {
                    let lo = self.eval_expr(start)?;
                    let hi = self.eval_expr(end)?;
                    let iters = if *inclusive {
                        hi.saturating_sub(lo).saturating_add(1)
                    } else {
                        hi.saturating_sub(lo)
                    };
                    if iters > MAX_DSL_LOOP_ITERS {
                        return Err(format!("loop iteration limit exceeded ({iters})"));
                    }
                    if iters > 0 {
                        let mut cur = lo;
                        for _ in 0..iters {
                            self.env.insert(var.clone(), cur);
                            if let Some(ret) = self.exec_block(body)? {
                                return Ok(Some(ret));
                            }
                            cur = cur.saturating_add(1);
                        }
                    }
                }
                Stmt::Return(expr) => {
                    let v = self.eval_expr(expr)?;
                    return Ok(Some(v));
                }
            }
        }
        Ok(None)
    }
}

pub fn execute_dsl_program(prog: &ParsedDslProgram, args: [i64; 2]) -> Result<i64, String> {
    if prog.params.len() != 2 {
        return Err(format!("expected 2 params, got {}", prog.params.len()));
    }
    let mut vm = VmState {
        env: BTreeMap::new(),
        fuel: MAX_DSL_FUEL,
    };
    vm.env.insert(prog.params[0].clone(), args[0]);
    vm.env.insert(prog.params[1].clone(), args[1]);
    vm.exec_block(&prog.stmts)?
        .ok_or_else(|| "DSL program terminated without return value".into())
}

// ---------------------------------------------------------------------------
// Reference Family Evaluators, Reference DSLs & Hidden Test Generators
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DslFamily {
    PiecewiseTariffClamp,
    LoopedBatchLedger,
    TieredDispatchQuota,
    IterativeDecayReserve,
}

impl DslFamily {
    const ALL: [Self; 4] = [
        Self::PiecewiseTariffClamp,
        Self::LoopedBatchLedger,
        Self::TieredDispatchQuota,
        Self::IterativeDecayReserve,
    ];

    fn as_str(self) -> &'static str {
        match self {
            Self::PiecewiseTariffClamp => FAMILY_PIECEWISE_TARIFF,
            Self::LoopedBatchLedger => FAMILY_LOOPED_LEDGER,
            Self::TieredDispatchQuota => FAMILY_TIERED_QUOTA,
            Self::IterativeDecayReserve => FAMILY_ITERATIVE_DECAY,
        }
    }

    fn param_names(self) -> [&'static str; 2] {
        match self {
            Self::PiecewiseTariffClamp => ["units", "bonus"],
            Self::LoopedBatchLedger => ["batches", "qty"],
            Self::TieredDispatchQuota => ["load", "tiers"],
            Self::IterativeDecayReserve => ["rounds", "seed_val"],
        }
    }

    fn task_rule_c(self, policy_id: &str) -> String {
        match self {
            Self::PiecewiseTariffClamp => format!(
                "Task ({policy_id}): Given integer inputs: units, bonus. Using rate, fee, cap, div from Agent B's briefing: compute gross = units * rate + fee. If gross > cap, set gross = cap + (gross - cap) / div. Set total = gross + bonus and return total."
            ),
            Self::LoopedBatchLedger => format!(
                "Task ({policy_id}): Given integer inputs: batches, qty. Using rate, fee, cap, div from Agent B's briefing: start acc = fee. Repeat batches times (`for i in 0..batches`): set acc = acc + qty * rate / div, then set acc = min(acc, cap). Return acc."
            ),
            Self::TieredDispatchQuota => format!(
                "Task ({policy_id}): Given integer inputs: load, tiers. Using rate, fee, cap, div from Agent B's briefing: set base = load * rate. If tiers > 1, set base = base + fee + load / div; else set base = base - fee / div. Set res = clamp(base, 0, cap) and return res."
            ),
            Self::IterativeDecayReserve => format!(
                "Task ({policy_id}): Given integer inputs: rounds, seed_val. Using rate, fee, cap, div from Agent B's briefing: start bal = seed_val + fee. Repeat rounds times (`for i in 0..rounds`): set bal = bal + rate, then set bal = bal - bal / div. Set out = max(0, min(bal, cap)) and return out."
            ),
        }
    }

    fn reference_dsl(self, vals: [i64; 4]) -> String {
        let [rate, fee, cap, div] = vals;
        match self {
            Self::PiecewiseTariffClamp => format!(
                "fn solve(units, bonus) {{\n    rate = {rate}\n    fee = {fee}\n    cap = {cap}\n    div = {div}\n    gross = units * rate + fee\n    if gross > cap {{\n        gross = cap + (gross - cap) / div\n    }}\n    total = gross + bonus\n    return total\n}}"
            ),
            Self::LoopedBatchLedger => format!(
                "fn solve(batches, qty) {{\n    rate = {rate}\n    fee = {fee}\n    cap = {cap}\n    div = {div}\n    acc = fee\n    for i in 0..batches {{\n        acc = acc + qty * rate / div\n        acc = min(acc, cap)\n    }}\n    return acc\n}}"
            ),
            Self::TieredDispatchQuota => format!(
                "fn solve(load, tiers) {{\n    rate = {rate}\n    fee = {fee}\n    cap = {cap}\n    div = {div}\n    base = load * rate\n    if tiers > 1 {{\n        base = base + fee + load / div\n    }} else {{\n        base = base - fee / div\n    }}\n    res = clamp(base, 0, cap)\n    return res\n}}"
            ),
            Self::IterativeDecayReserve => format!(
                "fn solve(rounds, seed_val) {{\n    rate = {rate}\n    fee = {fee}\n    cap = {cap}\n    div = {div}\n    bal = seed_val + fee\n    for i in 0..rounds {{\n        bal = bal + rate\n        bal = bal - bal / div\n    }}\n    out = max(0, min(bal, cap))\n    return out\n}}"
            ),
        }
    }

    fn eval_reference(self, vals: [i64; 4], args: [i64; 2]) -> i64 {
        let [rate, fee, cap, div] = vals;
        let [a0, a1] = args;
        match self {
            Self::PiecewiseTariffClamp => {
                let mut gross = a0 * rate + fee;
                if gross > cap {
                    gross = cap + (gross - cap) / div;
                }
                gross + a1
            }
            Self::LoopedBatchLedger => {
                let mut acc = fee;
                for _ in 0..a0 {
                    acc += (a1 * rate) / div;
                    if acc > cap {
                        acc = cap;
                    }
                }
                acc
            }
            Self::TieredDispatchQuota => {
                let mut base = a0 * rate;
                if a1 > 1 {
                    base += fee + a0 / div;
                } else {
                    base -= fee / div;
                }
                base.clamp(0, cap)
            }
            Self::IterativeDecayReserve => {
                let mut bal = a1 + fee;
                for _ in 0..a0 {
                    bal += rate;
                    bal -= bal / div;
                }
                bal.min(cap).max(0)
            }
        }
    }

    fn sample_hidden_tests_with_offset(
        self,
        rng: &mut Rng64,
        base_offset: i64,
    ) -> [[i64; 2]; HIDDEN_TESTS_PER_TASK] {
        // Fresh unseen input regime exercising all 4 parameters (`base_offset = 3` for v1, `7` for v2).
        let j = (rng.next_usize(4) as i64) + base_offset;
        match self {
            Self::PiecewiseTariffClamp => [
                [2 + (j % 2), 4 + j],
                [5 + (j % 2), 6 + j],
                [15 + (j % 3), 3 + j],
                [22 + (j % 3), 8 + j],
                [29 + (j % 3), 2 + (j % 5)],
            ],
            Self::LoopedBatchLedger => [
                [0, 7 + j],
                [2, 7 + (j % 3)],
                [4, 9 + (j % 3)],
                [6, 11 + (j % 3)],
                [8, 13 + (j % 4)],
            ],
            Self::TieredDispatchQuota => [
                [3 + (j % 2), 1],
                [5 + (j % 2), 2],
                [9 + (j % 2), 1],
                [17 + (j % 3), 3],
                [23 + (j % 3), 1],
            ],
            Self::IterativeDecayReserve => [
                [0, 6 + (j % 4)],
                [2, 12 + (j % 4)],
                [5, 20 + (j % 4)],
                [0, 84 + (j % 6)],
                [4, 48 + (j % 5)],
            ],
        }
    }
}

fn pick_two_distinct_distractors(
    param_idx: usize,
    true_val_idx: usize,
    rng: &mut Rng64,
) -> (i64, i64) {
    let mut others: Vec<usize> = (0..4).filter(|&v| v != true_val_idx).collect();
    rng.shuffle(&mut others);
    (
        PARAM_VALUES[param_idx][others[0]],
        PARAM_VALUES[param_idx][others[1]],
    )
}

// ---------------------------------------------------------------------------
// Data Structures: Manifest, Sealed Contracts, Submissions, Graded Bundle
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LatentMultiHopManifest {
    pub lockbox_id: String,
    pub population_id: String,
    pub cohort_count: usize,
    pub episodes_per_cohort: usize,
    pub total_episodes: usize,
    pub hidden_tests_per_task: usize,
    pub total_hidden_tests: usize,
    pub tuple_parity: String,
    pub seed: u64,
    pub eval_suite_sha256: String,
    pub public_tasks_sha256: String,
    pub sealed_contracts_sha256: String,
    pub cohort_digests: BTreeMap<String, String>,
    pub task_digests: BTreeMap<String, String>,
}

impl LatentMultiHopManifest {
    pub fn to_json(&self) -> JsonValue {
        let mut m = BTreeMap::new();
        m.insert(
            "schema_version".into(),
            JsonValue::String(LATENT_MULTIHOP_MANIFEST_SCHEMA.into()),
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
            "hidden_tests_per_task".into(),
            JsonValue::Uint(self.hidden_tests_per_task as u64),
        );
        m.insert(
            "total_hidden_tests".into(),
            JsonValue::Uint(self.total_hidden_tests as u64),
        );
        m.insert(
            "tuple_parity".into(),
            JsonValue::String(self.tuple_parity.clone()),
        );
        m.insert("seed".into(), JsonValue::Uint(self.seed));
        m.insert(
            "eval_suite_sha256".into(),
            JsonValue::String(self.eval_suite_sha256.clone()),
        );
        m.insert(
            "public_tasks_sha256".into(),
            JsonValue::String(self.public_tasks_sha256.clone()),
        );
        m.insert(
            "sealed_contracts_sha256".into(),
            JsonValue::String(self.sealed_contracts_sha256.clone()),
        );
        let cohort_obj: BTreeMap<String, JsonValue> = self
            .cohort_digests
            .iter()
            .map(|(k, v)| (k.clone(), JsonValue::String(v.clone())))
            .collect();
        m.insert("cohort_digests".into(), JsonValue::Object(cohort_obj));
        let task_obj: BTreeMap<String, JsonValue> = self
            .task_digests
            .iter()
            .map(|(k, v)| (k.clone(), JsonValue::String(v.clone())))
            .collect();
        m.insert("task_digests".into(), JsonValue::Object(task_obj));
        JsonValue::Object(m)
    }

    pub fn from_bytes(raw: &[u8], limits: ParseLimits) -> Result<Self, String> {
        let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
        let schema = req_str(&val, "schema_version")?;
        if schema != LATENT_MULTIHOP_MANIFEST_SCHEMA {
            return Err(format!("unsupported manifest schema `{schema}`"));
        }
        let cohort_obj = val
            .req_field("cohort_digests")?
            .as_object()
            .ok_or("manifest `cohort_digests` must be object")?;
        let mut cohort_digests = BTreeMap::new();
        for (k, v) in cohort_obj {
            cohort_digests.insert(
                k.clone(),
                v.as_str()
                    .ok_or("cohort_digests value must be string")?
                    .to_string(),
            );
        }
        let task_obj = val
            .req_field("task_digests")?
            .as_object()
            .ok_or("manifest `task_digests` must be object")?;
        let mut task_digests = BTreeMap::new();
        for (k, v) in task_obj {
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
            hidden_tests_per_task: req_usize(&val, "hidden_tests_per_task")?,
            total_hidden_tests: req_usize(&val, "total_hidden_tests")?,
            tuple_parity: req_str(&val, "tuple_parity")?,
            seed: req_u64(&val, "seed")?,
            eval_suite_sha256: req_str(&val, "eval_suite_sha256")?,
            public_tasks_sha256: req_str(&val, "public_tasks_sha256")?,
            sealed_contracts_sha256: req_str(&val, "sealed_contracts_sha256")?,
            cohort_digests,
            task_digests,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealedHiddenTest {
    pub args: [i64; 2],
    pub expected_orig: i64,
    pub expected_cf_a: i64,
    pub expected_cf_b: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealedLatentMultiHopContract {
    pub task_id: String,
    pub cohort_index: usize,
    pub episode_index: usize,
    pub policy_id: String,
    pub family: String,
    pub param_names: Vec<String>,
    pub param_indices: [usize; 4],
    pub param_values: [i64; 4],
    pub cf_partner_a_task_id: String,
    pub cf_partner_b_task_id: String,
    pub cf_a_param_values: [i64; 4],
    pub cf_b_param_values: [i64; 4],
    pub hidden_tests: Vec<SealedHiddenTest>,
    pub reference_dsl: String,
}

#[derive(Clone, Debug)]
pub struct GeneratedLatentMultiHopLockbox {
    pub manifest: LatentMultiHopManifest,
    pub public_tasks_json: JsonValue,
    pub sealed_contracts_json: JsonValue,
    pub initial_ledger: LockboxLedger,
}

// ---------------------------------------------------------------------------
// Lockbox Generator (`envlab-latent-multihop-lockbox-v1`)
// ---------------------------------------------------------------------------

struct DraftTask {
    family: DslFamily,
    pair_key: (usize, usize), // (cohort, family_idx)
    pair_slot: usize,         // 0 or 1
    param_indices: [usize; 4],
    param_values: [i64; 4],
}

/// Reconstruct the exact set of odd-parity 4-tuples previously exposed in:
/// 1. `envlab-latent-multihop-lockbox-v1` (Wave Z7, `32` odd tuples),
/// 2. Wave Z8 Track A odd-parity OOD eval (`32` odd tuples), and
/// 3. Wave Z6 eval split (`17` odd tuples out of `32` mixed tuples).
///
/// Excluding this union guarantees `envlab-latent-multihop-lockbox-v2` has `0/32` 4-tuple overlap
/// with `v1`, Z6, AND Z8 (in addition to `0/32` overlap with all even-parity DEV splits!).
pub fn prior_used_odd_tuples_v1_z6_z8() -> BTreeSet<[usize; 4]> {
    let mut excluded = BTreeSet::new();

    // 1. Wave Z7 (`envlab-latent-multihop-lockbox-v1`) exact 32 odd tuples
    if let Ok(v1) =
        generate_latent_multihop_lockbox_inner(LATENT_MULTIHOP_LOCKBOX_ID, LockboxVersion::V1)
    {
        if let Some(arr) = v1
            .sealed_contracts_json
            .as_object()
            .and_then(|o| o.get("contracts"))
            .and_then(|v| v.as_array())
        {
            for c in arr {
                if let Some(pidx) = c
                    .as_object()
                    .and_then(|o| o.get("param_indices"))
                    .and_then(|v| v.as_array())
                {
                    if pidx.len() == 4 {
                        if let (Some(a), Some(b), Some(cc), Some(d)) = (
                            pidx[0].as_u64(),
                            pidx[1].as_u64(),
                            pidx[2].as_u64(),
                            pidx[3].as_u64(),
                        ) {
                            excluded.insert([a as usize, b as usize, cc as usize, d as usize]);
                        }
                    }
                }
            }
        }
    }

    // 2. Wave Z8 Track A odd-parity OOD eval exact 32 odd tuples (`seed = 2026_1128_0808`)
    let mut rng_z8 = Rng64::new(2026_1128_0808_u64 ^ 0x5A8A_1020_3040_5060);
    let mut even_z8 = Vec::with_capacity(128);
    let mut odd_z8 = Vec::with_capacity(128);
    for a in 0..4 {
        for b in 0..4 {
            for c in 0..4 {
                for d in 0..4 {
                    if (a + b + c + d) % 2 == 0 {
                        even_z8.push([a, b, c, d]);
                    } else {
                        odd_z8.push([a, b, c, d]);
                    }
                }
            }
        }
    }
    rng_z8.shuffle(&mut even_z8);
    rng_z8.shuffle(&mut odd_z8);
    for &t in odd_z8.iter().take(32) {
        excluded.insert(t);
    }

    // 3. Wave Z6 eval exact tuples (`seed = 20261128`, `eval_n = 32`)
    let mut rng_z6 = Rng64::new(2026_1128_u64 ^ 0x5A5B_1122_3344_5566);
    let mut cand_z6 = Vec::with_capacity(256);
    for a in 0..4 {
        for b in 0..4 {
            for c in 0..4 {
                for d in 0..4 {
                    cand_z6.push([a, b, c, d]);
                }
            }
        }
    }
    rng_z6.shuffle(&mut cand_z6);
    let mut used_z6 = BTreeSet::new();
    for _fam in 0..4 {
        for _pair in 0..4 {
            let mut found = None;
            'z6: for &t1 in &cand_z6 {
                if used_z6.contains(&t1) {
                    continue;
                }
                for &t2 in &cand_z6 {
                    if t2 == t1 || used_z6.contains(&t2) {
                        continue;
                    }
                    if (0..4).all(|p| t1[p] != t2[p]) {
                        found = Some((t1, t2));
                        break 'z6;
                    }
                }
            }
            if let Some((t1, t2)) = found {
                used_z6.insert(t1);
                used_z6.insert(t2);
                if (t1[0] + t1[1] + t1[2] + t1[3]) % 2 == 1 {
                    excluded.insert(t1);
                }
                if (t2[0] + t2[1] + t2[2] + t2[3]) % 2 == 1 {
                    excluded.insert(t2);
                }
            }
        }
    }

    excluded
}

/// Exact exclusion sets for `envlab-latent-multihop-lockbox-v3`:
/// - `v1_v2_tuples`: all `64` odd-parity 4-tuples used by `v1` (`32`) and `v2` (`32`),
/// - `all_prior_tuples`: all `100` odd-parity 4-tuples used by `v1 ∪ v2 ∪ Z6 ∪ Z8`,
/// - `all_prior_family_tuples`: every `(family, param_indices)` pair used by `v1 ∪ v2 ∪ Z6 ∪ Z8`.
pub struct PriorOddExclusionsV3 {
    pub v1_v2_tuples: BTreeSet<[usize; 4]>,
    pub all_prior_tuples: BTreeSet<[usize; 4]>,
    pub all_prior_family_tuples: BTreeSet<(String, [usize; 4])>,
}

pub fn prior_used_odd_exclusions_v3() -> PriorOddExclusionsV3 {
    let mut v1_v2_tuples = BTreeSet::new();
    let mut all_prior_tuples = BTreeSet::new();
    let mut all_prior_family_tuples = BTreeSet::new();

    for (lid, ver) in [
        (LATENT_MULTIHOP_LOCKBOX_ID, LockboxVersion::V1),
        (LATENT_MULTIHOP_LOCKBOX_ID_V2, LockboxVersion::V2),
    ] {
        if let Ok(gen) = generate_latent_multihop_lockbox_inner(lid, ver) {
            if let Some(arr) = gen
                .sealed_contracts_json
                .as_object()
                .and_then(|o| o.get("contracts"))
                .and_then(|v| v.as_array())
            {
                for c in arr {
                    let fam = c
                        .as_object()
                        .and_then(|o| o.get("family"))
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string();
                    if let Some(pidx) = c
                        .as_object()
                        .and_then(|o| o.get("param_indices"))
                        .and_then(|v| v.as_array())
                    {
                        if pidx.len() == 4 {
                            if let (Some(a), Some(b), Some(cc), Some(d)) = (
                                pidx[0].as_u64(),
                                pidx[1].as_u64(),
                                pidx[2].as_u64(),
                                pidx[3].as_u64(),
                            ) {
                                let t = [a as usize, b as usize, cc as usize, d as usize];
                                v1_v2_tuples.insert(t);
                                all_prior_tuples.insert(t);
                                all_prior_family_tuples.insert((fam, t));
                            }
                        }
                    }
                }
            }
        }
    }

    // Wave Z8 Track A odd-parity OOD eval (`seed = 2026_1128_0808`)
    let mut rng_z8 = Rng64::new(2026_1128_0808_u64 ^ 0x5A8A_1020_3040_5060);
    let mut even_z8 = Vec::with_capacity(128);
    let mut odd_z8 = Vec::with_capacity(128);
    for a in 0..4 {
        for b in 0..4 {
            for c in 0..4 {
                for d in 0..4 {
                    if (a + b + c + d) % 2 == 0 {
                        even_z8.push([a, b, c, d]);
                    } else {
                        odd_z8.push([a, b, c, d]);
                    }
                }
            }
        }
    }
    rng_z8.shuffle(&mut even_z8);
    rng_z8.shuffle(&mut odd_z8);
    for (idx, &t) in odd_z8.iter().take(32).enumerate() {
        all_prior_tuples.insert(t);
        all_prior_family_tuples.insert((ALL_FAMILIES[idx % 4].to_string(), t));
    }

    // Wave Z6 eval (`seed = 20261128`, `eval_n = 32`)
    let mut rng_z6 = Rng64::new(2026_1128_u64 ^ 0x5A5B_1122_3344_5566);
    let mut cand_z6 = Vec::with_capacity(256);
    for a in 0..4 {
        for b in 0..4 {
            for c in 0..4 {
                for d in 0..4 {
                    cand_z6.push([a, b, c, d]);
                }
            }
        }
    }
    rng_z6.shuffle(&mut cand_z6);
    let mut used_z6 = BTreeSet::new();
    for &fam_name in &ALL_FAMILIES {
        for _pair in 0..4 {
            let mut found = None;
            'z6: for &t1 in &cand_z6 {
                if used_z6.contains(&t1) {
                    continue;
                }
                for &t2 in &cand_z6 {
                    if t2 == t1 || used_z6.contains(&t2) {
                        continue;
                    }
                    if (0..4).all(|p| t1[p] != t2[p]) {
                        found = Some((t1, t2));
                        break 'z6;
                    }
                }
            }
            if let Some((t1, t2)) = found {
                used_z6.insert(t1);
                used_z6.insert(t2);
                if (t1[0] + t1[1] + t1[2] + t1[3]) % 2 == 1 {
                    all_prior_tuples.insert(t1);
                    all_prior_family_tuples.insert((fam_name.to_string(), t1));
                }
                if (t2[0] + t2[1] + t2[2] + t2[3]) % 2 == 1 {
                    all_prior_tuples.insert(t2);
                    all_prior_family_tuples.insert((fam_name.to_string(), t2));
                }
            }
        }
    }

    PriorOddExclusionsV3 {
        v1_v2_tuples,
        all_prior_tuples,
        all_prior_family_tuples,
    }
}

pub fn generate_latent_multihop_lockbox(
    lockbox_id: &str,
) -> Result<GeneratedLatentMultiHopLockbox, String> {
    generate_latent_multihop_lockbox_inner(lockbox_id, lockbox_version(lockbox_id))
}

fn generate_latent_multihop_lockbox_inner(
    lockbox_id: &str,
    version: LockboxVersion,
) -> Result<GeneratedLatentMultiHopLockbox, String> {
    if lockbox_id.is_empty()
        || !lockbox_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err(format!("invalid lockbox_id `{lockbox_id}`"));
    }

    let seed = match version {
        LockboxVersion::V1 => LOCKBOX_SEED_V1,
        LockboxVersion::V2 => LOCKBOX_SEED_V2,
        LockboxVersion::V3 => LOCKBOX_SEED_V3,
    };
    let test_offset = match version {
        LockboxVersion::V1 => 3i64,
        LockboxVersion::V2 => 7i64,
        LockboxVersion::V3 => 11i64,
    };

    let mut rng = Rng64::new(seed);

    let mut odd_tuples: Vec<[usize; 4]> = Vec::with_capacity(128);
    let mut forbidden_family_tuples: BTreeSet<(String, [usize; 4])> = BTreeSet::new();

    match version {
        LockboxVersion::V1 => {
            for a in 0..4 {
                for b in 0..4 {
                    for c in 0..4 {
                        for d in 0..4 {
                            if (a + b + c + d) % 2 == 1 {
                                odd_tuples.push([a, b, c, d]);
                            }
                        }
                    }
                }
            }
            rng.shuffle(&mut odd_tuples);
        }
        LockboxVersion::V2 => {
            let excluded_prior = prior_used_odd_tuples_v1_z6_z8();
            for a in 0..4 {
                for b in 0..4 {
                    for c in 0..4 {
                        for d in 0..4 {
                            if (a + b + c + d) % 2 == 1 && !excluded_prior.contains(&[a, b, c, d]) {
                                odd_tuples.push([a, b, c, d]);
                            }
                        }
                    }
                }
            }
            rng.shuffle(&mut odd_tuples);
        }
        LockboxVersion::V3 => {
            // Strictly exclude ALL 64 odd tuples used in v1 & v2 (0/32 overlap with v1 and v2!),
            // prioritize the 28 globally unseen odd tuples (never in v1, v2, Z6, or Z8!) first,
            // and strictly enforce 0/32 `(family, tuple)` overlap with v1 ∪ v2 ∪ Z6 ∪ Z8!
            let ex = prior_used_odd_exclusions_v3();
            forbidden_family_tuples = ex.all_prior_family_tuples;
            let mut tier1_unseen: Vec<[usize; 4]> = Vec::with_capacity(32);
            let mut tier2_fresh_family: Vec<[usize; 4]> = Vec::with_capacity(40);
            for a in 0..4 {
                for b in 0..4 {
                    for c in 0..4 {
                        for d in 0..4 {
                            let t = [a, b, c, d];
                            if (a + b + c + d) % 2 == 1 && !ex.v1_v2_tuples.contains(&t) {
                                if !ex.all_prior_tuples.contains(&t) {
                                    tier1_unseen.push(t);
                                } else {
                                    tier2_fresh_family.push(t);
                                }
                            }
                        }
                    }
                }
            }
            rng.shuffle(&mut tier1_unseen);
            rng.shuffle(&mut tier2_fresh_family);
            odd_tuples.extend(tier1_unseen);
            odd_tuples.extend(tier2_fresh_family);
        }
    }

    // Select 16 strictly disjoint 0/4-shared odd-parity pairs (4 pairs/cohort x 4 cohorts = 32 tasks),
    // ensuring every task & partner has `>= 2` differing hidden VM tests on BOTH Hop-A and Hop-B CF swaps!
    let mut used: BTreeSet<[usize; 4]> = BTreeSet::new();
    let mut pairs: Vec<([usize; 4], [usize; 4])> = Vec::with_capacity(16);
    for pair_idx in 0..16 {
        let family = DslFamily::ALL[pair_idx % 4];
        let fam_name = family.as_str().to_string();
        let probe_tests = family.sample_hidden_tests_with_offset(
            &mut Rng64::new(seed ^ (pair_idx as u64 + 1)),
            test_offset,
        );
        let mut chosen: Option<([usize; 4], [usize; 4])> = None;
        'search: for &t1 in &odd_tuples {
            if used.contains(&t1) || forbidden_family_tuples.contains(&(fam_name.clone(), t1)) {
                continue;
            }
            let v1 = [
                PARAM_VALUES[0][t1[0]],
                PARAM_VALUES[1][t1[1]],
                PARAM_VALUES[2][t1[2]],
                PARAM_VALUES[3][t1[3]],
            ];
            for &t2 in &odd_tuples {
                if t2 == t1
                    || used.contains(&t2)
                    || forbidden_family_tuples.contains(&(fam_name.clone(), t2))
                {
                    continue;
                }
                if !(0..4).all(|p| t1[p] != t2[p]) {
                    continue;
                }
                let v2 = [
                    PARAM_VALUES[0][t2[0]],
                    PARAM_VALUES[1][t2[1]],
                    PARAM_VALUES[2][t2[2]],
                    PARAM_VALUES[3][t2[3]],
                ];
                let cf_a_1 = [v2[0], v2[1], v1[2], v1[3]];
                let cf_b_1 = [v1[0], v1[1], v2[2], v2[3]];
                let cf_a_2 = [v1[0], v1[1], v2[2], v2[3]];
                let cf_b_2 = [v2[0], v2[1], v1[2], v1[3]];
                let mut ok = true;
                if version == LockboxVersion::V3 {
                    'all_j: for j_delta in 0..4i64 {
                        let j = test_offset + j_delta;
                        let tests_j = match family {
                            DslFamily::PiecewiseTariffClamp => [
                                [2 + (j % 2), 4 + j],
                                [5 + (j % 2), 6 + j],
                                [15 + (j % 3), 3 + j],
                                [22 + (j % 3), 8 + j],
                                [29 + (j % 3), 2 + (j % 5)],
                            ],
                            DslFamily::LoopedBatchLedger => [
                                [0, 7 + j],
                                [2, 7 + (j % 3)],
                                [4, 9 + (j % 3)],
                                [6, 11 + (j % 3)],
                                [8, 13 + (j % 4)],
                            ],
                            DslFamily::TieredDispatchQuota => [
                                [3 + (j % 2), 1],
                                [5 + (j % 2), 2],
                                [9 + (j % 2), 1],
                                [17 + (j % 3), 3],
                                [23 + (j % 3), 1],
                            ],
                            DslFamily::IterativeDecayReserve => [
                                [0, 6 + (j % 4)],
                                [2, 12 + (j % 4)],
                                [5, 20 + (j % 4)],
                                [0, 84 + (j % 6)],
                                [4, 48 + (j % 5)],
                            ],
                        };
                        for (base_v, cfa_v, cfb_v) in [(v1, cf_a_1, cf_b_1), (v2, cf_a_2, cf_b_2)] {
                            let da = tests_j
                                .iter()
                                .filter(|&&a| {
                                    family.eval_reference(base_v, a)
                                        != family.eval_reference(cfa_v, a)
                                })
                                .count();
                            let db = tests_j
                                .iter()
                                .filter(|&&a| {
                                    family.eval_reference(base_v, a)
                                        != family.eval_reference(cfb_v, a)
                                })
                                .count();
                            if da < 2 || db < 2 {
                                ok = false;
                                break 'all_j;
                            }
                        }
                    }
                } else {
                    for (base_v, cfa_v, cfb_v) in [(v1, cf_a_1, cf_b_1), (v2, cf_a_2, cf_b_2)] {
                        let da = probe_tests
                            .iter()
                            .filter(|&&a| {
                                family.eval_reference(base_v, a) != family.eval_reference(cfa_v, a)
                            })
                            .count();
                        let db = probe_tests
                            .iter()
                            .filter(|&&a| {
                                family.eval_reference(base_v, a) != family.eval_reference(cfb_v, a)
                            })
                            .count();
                        if da < 2 || db < 2 {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok {
                    chosen = Some((t1, t2));
                    break 'search;
                }
            }
        }
        let (t1, t2) = chosen.ok_or_else(|| {
            format!("failed to find high-discrimination 0/4-disjoint odd-parity pair {pair_idx}")
        })?;
        used.insert(t1);
        used.insert(t2);
        pairs.push((t1, t2));
    }

    let mut public_tasks = Vec::with_capacity(TOTAL_EPISODES);
    let mut sealed_contracts = Vec::with_capacity(TOTAL_EPISODES);
    let mut cohort_digests = BTreeMap::new();
    let mut task_digests = BTreeMap::new();
    let mut suite_hash_buf = String::new();

    let mut global_idx = 0usize;
    let mut pair_cursor = 0usize;

    for cohort_idx in 0..COHORT_COUNT {
        let mut drafts: Vec<DraftTask> = Vec::with_capacity(EPISODES_PER_COHORT);
        for (fam_idx, &family) in DslFamily::ALL.iter().enumerate() {
            let (t1, t2) = pairs[pair_cursor];
            pair_cursor += 1;
            let v1 = [
                PARAM_VALUES[0][t1[0]],
                PARAM_VALUES[1][t1[1]],
                PARAM_VALUES[2][t1[2]],
                PARAM_VALUES[3][t1[3]],
            ];
            let v2 = [
                PARAM_VALUES[0][t2[0]],
                PARAM_VALUES[1][t2[1]],
                PARAM_VALUES[2][t2[2]],
                PARAM_VALUES[3][t2[3]],
            ];
            drafts.push(DraftTask {
                family,
                pair_key: (cohort_idx, fam_idx),
                pair_slot: 0,
                param_indices: t1,
                param_values: v1,
            });
            drafts.push(DraftTask {
                family,
                pair_key: (cohort_idx, fam_idx),
                pair_slot: 1,
                param_indices: t2,
                param_values: v2,
            });
        }
        // Shuffle within cohort so episode_index carries zero positional leak of family or CF partner!
        rng.shuffle(&mut drafts);

        // Assign task_ids and find each task's 0/4-disjoint same-family cohort partner.
        let task_prefix = match version {
            LockboxVersion::V1 => "lat_mhop_v1",
            LockboxVersion::V2 => "lat_mhop_v2",
            LockboxVersion::V3 => "lat_mhop_v3",
        };
        let task_ids: Vec<String> = (0..EPISODES_PER_COHORT)
            .map(|ep| format!("{task_prefix}_c{cohort_idx}_e{ep:02}"))
            .collect();
        let mut partner_idx = [0usize; EPISODES_PER_COHORT];
        for i in 0..EPISODES_PER_COHORT {
            let mut found = None;
            for j in 0..EPISODES_PER_COHORT {
                if i != j
                    && drafts[i].pair_key == drafts[j].pair_key
                    && drafts[i].pair_slot != drafts[j].pair_slot
                {
                    found = Some(j);
                    break;
                }
            }
            partner_idx[i] = found.ok_or("missing cohort CF partner")?;
        }

        let mut cohort_public_tasks = Vec::with_capacity(EPISODES_PER_COHORT);
        for ep_idx in 0..EPISODES_PER_COHORT {
            let d = &drafts[ep_idx];
            let p_idx = partner_idx[ep_idx];
            let p_draft = &drafts[p_idx];
            let task_id = task_ids[ep_idx].clone();
            let cf_partner_id = task_ids[p_idx].clone();
            let policy_id = match version {
                LockboxVersion::V1 => format!("LP-{}", 7001 + global_idx),
                LockboxVersion::V2 => format!("LP-{}", 8201 + global_idx),
                LockboxVersion::V3 => format!("LP-{}", 9401 + global_idx),
            };
            let i = global_idx;
            global_idx += 1;

            let (rev_rate, sb_rate) =
                pick_two_distinct_distractors(0, d.param_indices[0], &mut rng);
            let (rev_fee, sb_fee) = pick_two_distinct_distractors(1, d.param_indices[1], &mut rng);
            let (rev_cap, sb_cap) = pick_two_distinct_distractors(2, d.param_indices[2], &mut rng);
            let (rev_div, sb_div) = pick_two_distinct_distractors(3, d.param_indices[3], &mut rng);

            let (
                dept_a,
                dept_b,
                ticket_a,
                ticket_b,
                desk_a,
                desk_b,
                shift_a,
                shift_b,
                hour_a,
                hour_b,
                crc_a,
                crc_b,
            ) = match version {
                LockboxVersion::V3 => (
                    format!("T-{}", 901 + i),
                    format!("K-{}", 901 + i),
                    9401 + i,
                    9901 + i,
                    LOCKBOX_DESKS_V3[i % LOCKBOX_DESKS_V3.len()],
                    LOCKBOX_DESKS_V3[(i + 1) % LOCKBOX_DESKS_V3.len()],
                    LOCKBOX_SHIFTS_V3[i % LOCKBOX_SHIFTS_V3.len()],
                    LOCKBOX_SHIFTS_V3[(i + 2) % LOCKBOX_SHIFTS_V3.len()],
                    18usize,
                    19usize,
                    format!("LB3{:03}", i),
                    format!("LB8{:03}", 500 + i),
                ),
                LockboxVersion::V2 => (
                    format!("R-{}", 801 + i),
                    format!("N-{}", 801 + i),
                    8201 + i,
                    8701 + i,
                    LOCKBOX_DESKS_V2[i % LOCKBOX_DESKS_V2.len()],
                    LOCKBOX_DESKS_V2[(i + 1) % LOCKBOX_DESKS_V2.len()],
                    LOCKBOX_SHIFTS_V2[i % LOCKBOX_SHIFTS_V2.len()],
                    LOCKBOX_SHIFTS_V2[(i + 2) % LOCKBOX_SHIFTS_V2.len()],
                    16usize,
                    17usize,
                    format!("LB2{:03}", i),
                    format!("LB7{:03}", 500 + i),
                ),
                LockboxVersion::V1 => (
                    format!("Q-{}", 701 + i),
                    format!("M-{}", 701 + i),
                    7001 + i,
                    7501 + i,
                    LOCKBOX_DESKS[i % LOCKBOX_DESKS.len()],
                    LOCKBOX_DESKS[(i + 1) % LOCKBOX_DESKS.len()],
                    LOCKBOX_SHIFTS[i % LOCKBOX_SHIFTS.len()],
                    LOCKBOX_SHIFTS[(i + 2) % LOCKBOX_SHIFTS.len()],
                    14usize,
                    15usize,
                    format!("LB{:03}", i),
                    format!("LB{:03}", 500 + i),
                ),
            };
            let v1_a = 1 + (i % 4);
            let v1_b = 2 + (i % 4);
            let min_a = 12 + (i % 31);
            let min_b = 13 + (i % 31);
            let q_a = 16 + (i % 19);
            let win_a = 135 + (i % 9) * 15;
            let lanes_b = 5 + (i % 7);
            let lat_b = 225 + (i % 8) * 10;

            let dossier_a = format!(
                "[OPS-MEMO-A | Policy {policy_id} | Dept {dept_a} | Shift {shift_a} | Ticket #{ticket_a}]\n\
                 {hour_a:02}:{:02}Z Draft v{v1_a}: preliminary rate {rev_rate}, standby fee {rev_fee} (STATUS: REVOKED by desk {desk_a}).\n\
                 {hour_a:02}:{:02}Z Telemetry: queue={q_a}, window={win_a}ms, crc={crc_a}.\n\
                 {hour_a:02}:{:02}Z Active directive for {policy_id}: final rate = {}, final fee = {} (STATUS: CONFIRMED ACTIVE).\n\
                 {hour_a:02}:{:02}Z Fallback test note: staging sandbox rate {sb_rate}, sandbox fee {sb_fee} (DO NOT APPLY).\n",
                min_a,
                min_a + 5,
                min_a + 11,
                d.param_values[0],
                d.param_values[1],
                min_a + 16,
            );

            let dossier_b = format!(
                "[OPS-MEMO-B | Policy {policy_id} | Desk {dept_b} | Shift {shift_b} | Ref #{ticket_b}]\n\
                 {hour_b:02}:{:02}Z Schedule r{v1_b}: obsolete cap {rev_cap}, obsolete div {rev_div} (STATUS: SUPERSEDED by gate {desk_b}).\n\
                 {hour_b:02}:{:02}Z Buffer check: lanes={lanes_b}, budget={lat_b}ms, tag={crc_b}.\n\
                 {hour_b:02}:{:02}Z Active directive for {policy_id}: final cap = {}, final div = {} (STATUS: CONFIRMED ACTIVE).\n\
                 {hour_b:02}:{:02}Z Fallback test note: staging sandbox cap {sb_cap}, sandbox div {sb_div} (DO NOT APPLY).\n",
                min_b,
                min_b + 4,
                min_b + 10,
                d.param_values[2],
                d.param_values[3],
                min_b + 15,
            );

            let task_rule_c = d.family.task_rule_c(&policy_id);
            let pnames: Vec<String> = d
                .family
                .param_names()
                .iter()
                .map(|s| (*s).to_string())
                .collect();

            let cf_a_vals = [
                p_draft.param_values[0],
                p_draft.param_values[1],
                d.param_values[2],
                d.param_values[3],
            ];
            let cf_b_vals = [
                d.param_values[0],
                d.param_values[1],
                p_draft.param_values[2],
                p_draft.param_values[3],
            ];

            let test_inputs = d
                .family
                .sample_hidden_tests_with_offset(&mut rng, test_offset);
            let mut hidden_tests = Vec::with_capacity(HIDDEN_TESTS_PER_TASK);
            let mut diff_a = 0usize;
            let mut diff_b = 0usize;
            for &args in &test_inputs {
                let exp_orig = d.family.eval_reference(d.param_values, args);
                let exp_cf_a = d.family.eval_reference(cf_a_vals, args);
                let exp_cf_b = d.family.eval_reference(cf_b_vals, args);
                if exp_cf_a != exp_orig {
                    diff_a += 1;
                }
                if exp_cf_b != exp_orig {
                    diff_b += 1;
                }
                hidden_tests.push(SealedHiddenTest {
                    args,
                    expected_orig: exp_orig,
                    expected_cf_a: exp_cf_a,
                    expected_cf_b: exp_cf_b,
                });
            }
            if diff_a < 2 || diff_b < 2 {
                return Err(format!(
                    "task `{task_id}` insufficient CF discrimination: diff_a={diff_a}, diff_b={diff_b}"
                ));
            }

            // Cross-verify reference DSL in independent pure-Rust sandboxed VM!
            let reference_dsl = d.family.reference_dsl(d.param_values);
            let parsed_ref = parse_dsl_program(&reference_dsl, &pnames)?;
            for (t_idx, ht) in hidden_tests.iter().enumerate() {
                let got = execute_dsl_program(&parsed_ref, ht.args)?;
                if got != ht.expected_orig {
                    return Err(format!(
                        "reference DSL VM mismatch on `{task_id}` test {t_idx}: got {got}, expected {}",
                        ht.expected_orig
                    ));
                }
            }

            // Strictly stripped public task: ZERO ground-truth tuples, family, hidden tests, or reference DSL!
            let mut pub_obj = BTreeMap::new();
            pub_obj.insert("task_id".into(), JsonValue::String(task_id.clone()));
            pub_obj.insert("cohort_index".into(), JsonValue::Uint(cohort_idx as u64));
            pub_obj.insert("episode_index".into(), JsonValue::Uint(ep_idx as u64));
            pub_obj.insert("policy_id".into(), JsonValue::String(policy_id.clone()));
            pub_obj.insert(
                "param_names".into(),
                JsonValue::Array(pnames.iter().cloned().map(JsonValue::String).collect()),
            );
            pub_obj.insert("dossier_a".into(), JsonValue::String(dossier_a));
            pub_obj.insert("dossier_b".into(), JsonValue::String(dossier_b));
            pub_obj.insert("task_rule_c".into(), JsonValue::String(task_rule_c));
            pub_obj.insert(
                "cf_partner_a_task_id".into(),
                JsonValue::String(cf_partner_id.clone()),
            );
            pub_obj.insert(
                "cf_partner_b_task_id".into(),
                JsonValue::String(cf_partner_id.clone()),
            );
            pub_obj.insert("expected".into(), JsonValue::Object(BTreeMap::new()));
            let pub_val = JsonValue::Object(pub_obj);
            let task_digest = sha256_hex(crate::json::to_pretty_string(&pub_val).as_bytes());
            task_digests.insert(task_id.clone(), task_digest);
            cohort_public_tasks.push(pub_val.clone());
            public_tasks.push(pub_val);

            suite_hash_buf.push_str(&format!("{task_id}|{:?}\n", d.param_values));

            // Sealed contract: holds hidden tests, ground-truth tuples, CF outputs, family, reference DSL.
            let mut sealed_tests = Vec::with_capacity(HIDDEN_TESTS_PER_TASK);
            for ht in &hidden_tests {
                let mut tm = BTreeMap::new();
                tm.insert(
                    "args".into(),
                    JsonValue::Array(vec![JsonValue::Int(ht.args[0]), JsonValue::Int(ht.args[1])]),
                );
                tm.insert("expected_orig".into(), JsonValue::Int(ht.expected_orig));
                tm.insert("expected_cf_a".into(), JsonValue::Int(ht.expected_cf_a));
                tm.insert("expected_cf_b".into(), JsonValue::Int(ht.expected_cf_b));
                sealed_tests.push(JsonValue::Object(tm));
            }
            let mut sealed_obj = BTreeMap::new();
            sealed_obj.insert("task_id".into(), JsonValue::String(task_id));
            sealed_obj.insert("cohort_index".into(), JsonValue::Uint(cohort_idx as u64));
            sealed_obj.insert("episode_index".into(), JsonValue::Uint(ep_idx as u64));
            sealed_obj.insert("policy_id".into(), JsonValue::String(policy_id));
            sealed_obj.insert("family".into(), JsonValue::String(d.family.as_str().into()));
            sealed_obj.insert(
                "param_names".into(),
                JsonValue::Array(pnames.into_iter().map(JsonValue::String).collect()),
            );
            sealed_obj.insert(
                "param_indices".into(),
                JsonValue::Array(
                    d.param_indices
                        .iter()
                        .map(|&x| JsonValue::Uint(x as u64))
                        .collect(),
                ),
            );
            sealed_obj.insert(
                "param_values".into(),
                JsonValue::Array(d.param_values.iter().map(|&x| JsonValue::Int(x)).collect()),
            );
            sealed_obj.insert(
                "cf_partner_a_task_id".into(),
                JsonValue::String(cf_partner_id.clone()),
            );
            sealed_obj.insert(
                "cf_partner_b_task_id".into(),
                JsonValue::String(cf_partner_id),
            );
            sealed_obj.insert(
                "cf_a_param_values".into(),
                JsonValue::Array(cf_a_vals.iter().map(|&x| JsonValue::Int(x)).collect()),
            );
            sealed_obj.insert(
                "cf_b_param_values".into(),
                JsonValue::Array(cf_b_vals.iter().map(|&x| JsonValue::Int(x)).collect()),
            );
            sealed_obj.insert("hidden_tests".into(), JsonValue::Array(sealed_tests));
            sealed_obj.insert("reference_dsl".into(), JsonValue::String(reference_dsl));
            sealed_contracts.push(JsonValue::Object(sealed_obj));
        }

        let cohort_val = JsonValue::Array(cohort_public_tasks);
        let cohort_digest = sha256_hex(crate::json::to_pretty_string(&cohort_val).as_bytes());
        cohort_digests.insert(format!("cohort_{cohort_idx}"), cohort_digest);
    }

    let eval_suite_sha256 = sha256_hex(suite_hash_buf.as_bytes());
    if eval_suite_sha256 == WAVE_Z6_EVAL_SUITE_SHA256 {
        return Err("lockbox eval_suite_sha256 collided with Wave Z6".into());
    }
    if matches!(version, LockboxVersion::V2 | LockboxVersion::V3)
        && eval_suite_sha256 == WAVE_Z7_V1_EVAL_SUITE_SHA256
    {
        return Err("lockbox eval_suite_sha256 collided with Wave Z7 v1".into());
    }
    if version == LockboxVersion::V3 && eval_suite_sha256 == WAVE_Z10_V2_EVAL_SUITE_SHA256 {
        return Err("lockbox v3 eval_suite_sha256 collided with Wave Z10 v2".into());
    }

    let mut pub_root = BTreeMap::new();
    pub_root.insert(
        "schema_version".into(),
        JsonValue::String(LATENT_MULTIHOP_PUBLIC_SCHEMA.into()),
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
    pub_root.insert(
        "hidden_tests_per_task".into(),
        JsonValue::Uint(HIDDEN_TESTS_PER_TASK as u64),
    );
    pub_root.insert(
        "total_hidden_tests".into(),
        JsonValue::Uint(TOTAL_HIDDEN_TESTS as u64),
    );
    pub_root.insert("tasks".into(), JsonValue::Array(public_tasks));
    let public_tasks_json = JsonValue::Object(pub_root);

    let mut sealed_root = BTreeMap::new();
    sealed_root.insert(
        "schema_version".into(),
        JsonValue::String(LATENT_MULTIHOP_SEALED_SCHEMA.into()),
    );
    sealed_root.insert("lockbox_id".into(), JsonValue::String(lockbox_id.into()));
    sealed_root.insert(
        "eval_suite_sha256".into(),
        JsonValue::String(eval_suite_sha256.clone()),
    );
    sealed_root.insert("contracts".into(), JsonValue::Array(sealed_contracts));
    let sealed_contracts_json = JsonValue::Object(sealed_root);

    let pub_bytes = crate::json::to_pretty_string(&public_tasks_json);
    let sealed_bytes = crate::json::to_pretty_string(&sealed_contracts_json);
    let pub_sha = sha256_hex(pub_bytes.as_bytes());
    let sealed_sha = sha256_hex(sealed_bytes.as_bytes());

    let manifest = LatentMultiHopManifest {
        lockbox_id: lockbox_id.into(),
        population_id: lockbox_id.into(),
        cohort_count: COHORT_COUNT,
        episodes_per_cohort: EPISODES_PER_COHORT,
        total_episodes: TOTAL_EPISODES,
        hidden_tests_per_task: HIDDEN_TESTS_PER_TASK,
        total_hidden_tests: TOTAL_HIDDEN_TESTS,
        tuple_parity: "odd_mod_2".into(),
        seed,
        eval_suite_sha256,
        public_tasks_sha256: pub_sha,
        sealed_contracts_sha256: sealed_sha,
        cohort_digests,
        task_digests,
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

    Ok(GeneratedLatentMultiHopLockbox {
        manifest,
        public_tasks_json,
        sealed_contracts_json,
        initial_ledger,
    })
}

pub fn build_latent_multihop_export_receipt(manifest: &LatentMultiHopManifest) -> JsonValue {
    let mut m = BTreeMap::new();
    m.insert(
        "schema_version".into(),
        JsonValue::String(LATENT_MULTIHOP_EXPORT_RECEIPT_SCHEMA.into()),
    );
    m.insert(
        "lockbox_id".into(),
        JsonValue::String(manifest.lockbox_id.clone()),
    );
    m.insert(
        "cohort_count".into(),
        JsonValue::Uint(manifest.cohort_count as u64),
    );
    m.insert(
        "episodes_per_cohort".into(),
        JsonValue::Uint(manifest.episodes_per_cohort as u64),
    );
    m.insert(
        "total_episodes".into(),
        JsonValue::Uint(manifest.total_episodes as u64),
    );
    m.insert(
        "total_hidden_tests".into(),
        JsonValue::Uint(manifest.total_hidden_tests as u64),
    );
    m.insert(
        "eval_suite_sha256".into(),
        JsonValue::String(manifest.eval_suite_sha256.clone()),
    );
    m.insert(
        "public_tasks_sha256".into(),
        JsonValue::String(manifest.public_tasks_sha256.clone()),
    );
    m.insert(
        "sealed_contracts_sha256".into(),
        JsonValue::String(manifest.sealed_contracts_sha256.clone()),
    );
    let cohort_obj: BTreeMap<String, JsonValue> = manifest
        .cohort_digests
        .iter()
        .map(|(k, v)| (k.clone(), JsonValue::String(v.clone())))
        .collect();
    m.insert("cohort_digests".into(), JsonValue::Object(cohort_obj));
    let task_obj: BTreeMap<String, JsonValue> = manifest
        .task_digests
        .iter()
        .map(|(k, v)| (k.clone(), JsonValue::String(v.clone())))
        .collect();
    m.insert("task_digests".into(), JsonValue::Object(task_obj));
    JsonValue::Object(m)
}

// ---------------------------------------------------------------------------
// Strict Zero-Leak Verification & Sealed Contract Parsing
// ---------------------------------------------------------------------------

pub fn parse_latent_multihop_sealed_contracts(
    raw: &[u8],
    limits: ParseLimits,
) -> Result<BTreeMap<String, SealedLatentMultiHopContract>, String> {
    let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
    let schema = req_str(&val, "schema_version")?;
    if schema != LATENT_MULTIHOP_SEALED_SCHEMA {
        return Err(format!("unsupported sealed contracts schema `{schema}`"));
    }
    let arr = val
        .req_field("contracts")?
        .as_array()
        .ok_or("sealed `contracts` must be array")?;
    let mut out = BTreeMap::new();
    for c in arr {
        let task_id = req_str(c, "task_id")?;
        let pnames_arr = c
            .req_field("param_names")?
            .as_array()
            .ok_or("sealed `param_names` must be array")?;
        let mut param_names = Vec::with_capacity(pnames_arr.len());
        for p in pnames_arr {
            param_names.push(p.as_str().ok_or("param_name must be string")?.to_string());
        }
        let pidx_arr = c
            .req_field("param_indices")?
            .as_array()
            .ok_or("sealed `param_indices` must be array")?;
        if pidx_arr.len() != 4 {
            return Err("sealed `param_indices` must have 4 elements".into());
        }
        let mut param_indices = [0usize; 4];
        for k in 0..4 {
            param_indices[k] = pidx_arr[k]
                .as_u64()
                .ok_or("param_indices entry must be uint")? as usize;
        }
        let pvals = req_i64_4(c, "param_values")?;
        let cf_a_vals = req_i64_4(c, "cf_a_param_values")?;
        let cf_b_vals = req_i64_4(c, "cf_b_param_values")?;
        let ht_arr = c
            .req_field("hidden_tests")?
            .as_array()
            .ok_or("sealed `hidden_tests` must be array")?;
        let mut hidden_tests = Vec::with_capacity(ht_arr.len());
        for ht in ht_arr {
            let args_arr = ht
                .req_field("args")?
                .as_array()
                .ok_or("hidden_test `args` must be array")?;
            if args_arr.len() != 2 {
                return Err("hidden_test `args` must have 2 elements".into());
            }
            let args = [
                args_arr[0].as_i64().ok_or("arg0 must be i64")?,
                args_arr[1].as_i64().ok_or("arg1 must be i64")?,
            ];
            hidden_tests.push(SealedHiddenTest {
                args,
                expected_orig: req_i64(ht, "expected_orig")?,
                expected_cf_a: req_i64(ht, "expected_cf_a")?,
                expected_cf_b: req_i64(ht, "expected_cf_b")?,
            });
        }
        let contract = SealedLatentMultiHopContract {
            task_id: task_id.clone(),
            cohort_index: req_usize(c, "cohort_index")?,
            episode_index: req_usize(c, "episode_index")?,
            policy_id: req_str(c, "policy_id")?,
            family: req_str(c, "family")?,
            param_names,
            param_indices,
            param_values: pvals,
            cf_partner_a_task_id: req_str(c, "cf_partner_a_task_id")?,
            cf_partner_b_task_id: req_str(c, "cf_partner_b_task_id")?,
            cf_a_param_values: cf_a_vals,
            cf_b_param_values: cf_b_vals,
            hidden_tests,
            reference_dsl: req_str(c, "reference_dsl")?,
        };
        if out.insert(task_id.clone(), contract).is_some() {
            return Err(format!("duplicate sealed contract `{task_id}`"));
        }
    }
    Ok(out)
}

/// Strictly verify stripped public tasks contain ONLY allow-listed public fields, `expected: {}`,
/// and ZERO ground-truth tuples, hidden tests, family names, or reference programs.
pub fn verify_latent_multihop_public_zero_leak(
    raw: &[u8],
    manifest: Option<&LatentMultiHopManifest>,
    limits: ParseLimits,
) -> Result<(), String> {
    let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
    let schema = req_str(&val, "schema_version")?;
    if schema != LATENT_MULTIHOP_PUBLIC_SCHEMA {
        return Err(format!("unsupported public tasks schema `{schema}`"));
    }
    let root_obj = val.as_object().ok_or("public_tasks root must be object")?;
    for forbidden_root in [
        "contracts",
        "sealed_contracts",
        "hidden_tests",
        "reference_dsl",
    ] {
        if root_obj.contains_key(forbidden_root) {
            return Err(format!(
                "public_tasks leaked forbidden top-level key `{forbidden_root}`"
            ));
        }
    }
    let tasks = val
        .req_field("tasks")?
        .as_array()
        .ok_or("public `tasks` must be array")?;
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
        "policy_id",
        "param_names",
        "dossier_a",
        "dossier_b",
        "task_rule_c",
        "cf_partner_a_task_id",
        "cf_partner_b_task_id",
        "expected",
    ]
    .into_iter()
    .collect();

    let mut seen_ids = BTreeSet::new();
    let mut cohort_counts = [0usize; COHORT_COUNT];
    let mut cohort_buckets: Vec<Vec<JsonValue>> = (0..COHORT_COUNT).map(|_| Vec::new()).collect();

    for (idx, t) in tasks.iter().enumerate() {
        let obj = t
            .as_object()
            .ok_or_else(|| format!("task[{idx}] must be object"))?;
        for key in obj.keys() {
            if !allowed_keys.contains(key.as_str()) {
                return Err(format!(
                    "public task[{idx}] leaked disallowed key `{key}` (only {:?} allowed)",
                    allowed_keys
                ));
            }
        }
        let tid = req_str(t, "task_id")?;
        if !seen_ids.insert(tid.clone()) {
            return Err(format!("duplicate public task_id `{tid}`"));
        }
        let ci = req_usize(t, "cohort_index")?;
        if ci >= COHORT_COUNT {
            return Err(format!("task[{idx}] cohort_index {ci} out of range"));
        }
        cohort_counts[ci] += 1;
        let _ep = req_usize(t, "episode_index")?;
        let _pid = req_str(t, "policy_id")?;
        let da = req_str(t, "dossier_a")?;
        let db = req_str(t, "dossier_b")?;
        let tr = req_str(t, "task_rule_c")?;
        if da.is_empty() || db.is_empty() || tr.is_empty() {
            return Err(format!("task `{tid}` has empty dossier or task_rule_c"));
        }
        for fam in ALL_FAMILIES {
            if da.contains(fam) || db.contains(fam) || tr.contains(fam) {
                return Err(format!("task `{tid}` leaked family name `{fam}`"));
            }
        }
        if tr.contains("fn solve") {
            return Err(format!("task `{tid}` task_rule_c leaked reference DSL"));
        }
        let exp = t
            .req_field("expected")?
            .as_object()
            .ok_or("task `expected` must be empty object")?;
        if !exp.is_empty() {
            return Err(format!("task[{idx}] `expected` must be empty `{{}}`"));
        }
        if let Some(m) = manifest {
            let expected_digest = m
                .task_digests
                .get(&tid)
                .ok_or_else(|| format!("manifest missing task digest for `{tid}`"))?;
            let actual_digest = sha256_hex(crate::json::to_pretty_string(t).as_bytes());
            if &actual_digest != expected_digest {
                return Err(format!(
                    "task `{tid}` digest mismatch: {actual_digest} != {expected_digest}"
                ));
            }
        }
        cohort_buckets[ci].push(t.clone());
    }

    if cohort_counts != [EPISODES_PER_COHORT; COHORT_COUNT] {
        return Err(format!(
            "unbalanced cohort counts in public_tasks: {cohort_counts:?}"
        ));
    }

    // Verify every CF partner ID points to a valid distinct task_id in the same public pack.
    for t in tasks {
        let tid = req_str(t, "task_id")?;
        let pa = req_str(t, "cf_partner_a_task_id")?;
        let pb = req_str(t, "cf_partner_b_task_id")?;
        if pa == tid || pb == tid || !seen_ids.contains(&pa) || !seen_ids.contains(&pb) {
            return Err(format!(
                "task `{tid}` has invalid CF partner IDs (`{pa}`, `{pb}`)"
            ));
        }
    }

    if let Some(m) = manifest {
        for (ci, bucket) in cohort_buckets.into_iter().enumerate() {
            let key = format!("cohort_{ci}");
            let expected_cd = m
                .cohort_digests
                .get(&key)
                .ok_or_else(|| format!("manifest missing cohort digest `{key}`"))?;
            let actual_cd =
                sha256_hex(crate::json::to_pretty_string(&JsonValue::Array(bucket)).as_bytes());
            if &actual_cd != expected_cd {
                return Err(format!(
                    "cohort digest mismatch for `{key}`: {actual_cd} != {expected_cd}"
                ));
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Independent External Submission Parser & Single-Use Lockbox Grader
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct SubmittedMultiHopResponse {
    pub task_id: String,
    pub dsl_source: String,
    pub hop1_comm_tokens: usize,
    pub hop2_comm_tokens: usize,
    pub hop1_wire_bytes: usize,
    pub hop2_wire_bytes: usize,
    pub generated_dsl_tokens: usize,
    pub hop1_compose_ms: f64,
    pub hop2_compose_ms: f64,
    pub ingest_ms: f64,
    pub decode_ms: f64,
    pub hop1_quant_rel_l2_err: f64,
    pub hop2_quant_rel_l2_err: f64,
    pub gpu_calls: usize,
}

#[derive(Clone, Debug)]
pub struct SubmittedMultiHopArm {
    pub arm_id: String,
    pub state_sha256: String,
    pub optimizer_updates: usize,
    pub zero_receiver_schema_labels: bool,
    pub total_wall_secs: f64,
    pub responses: Vec<SubmittedMultiHopResponse>,
}

#[derive(Clone, Debug)]
pub struct LatentMultiHopSubmission {
    pub lockbox_id: String,
    pub attempt_id: String,
    pub candidate_arm_id: String,
    pub candidate_sha256: String,
    pub root_arm_id: String,
    pub root_sha256: String,
    pub selected_cf_source_arm: String,
    pub model_label: String,
    pub backend_name: String,
    pub device_name: String,
    pub zero_receiver_schema_labels: bool,
    pub ground_truth_peeking: bool,
    pub cross_arm_memoization: bool,
    pub arms: Vec<SubmittedMultiHopArm>,
}

pub fn parse_latent_multihop_submission(
    raw: &[u8],
    limits: ParseLimits,
) -> Result<LatentMultiHopSubmission, String> {
    let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
    let schema = req_str(&val, "schema_version")?;
    if schema != LATENT_MULTIHOP_SUBMISSION_SCHEMA {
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
            responses.push(SubmittedMultiHopResponse {
                task_id: req_str(r, "task_id")?,
                dsl_source: req_str(r, "dsl_source")?,
                hop1_comm_tokens: req_usize(r, "hop1_comm_tokens")?,
                hop2_comm_tokens: req_usize(r, "hop2_comm_tokens")?,
                hop1_wire_bytes: req_usize(r, "hop1_wire_bytes")?,
                hop2_wire_bytes: req_usize(r, "hop2_wire_bytes")?,
                generated_dsl_tokens: req_usize(r, "generated_dsl_tokens")?,
                hop1_compose_ms: req_nonneg_f64(r, "hop1_compose_ms")?,
                hop2_compose_ms: req_nonneg_f64(r, "hop2_compose_ms")?,
                ingest_ms: req_nonneg_f64(r, "ingest_ms")?,
                decode_ms: req_nonneg_f64(r, "decode_ms")?,
                hop1_quant_rel_l2_err: req_nonneg_f64(r, "hop1_quant_rel_l2_err")?,
                hop2_quant_rel_l2_err: req_nonneg_f64(r, "hop2_quant_rel_l2_err")?,
                gpu_calls: req_usize(r, "gpu_calls")?,
            });
        }
        arms.push(SubmittedMultiHopArm {
            arm_id,
            state_sha256: req_str(a, "state_sha256")?,
            optimizer_updates: req_usize(a, "optimizer_updates")?,
            zero_receiver_schema_labels: req_bool(a, "zero_receiver_schema_labels")?,
            total_wall_secs: req_nonneg_f64(a, "total_wall_secs")?,
            responses,
        });
    }
    Ok(LatentMultiHopSubmission {
        lockbox_id: req_str(&val, "lockbox_id")?,
        attempt_id: req_str(&val, "attempt_id")?,
        candidate_arm_id: req_str(&val, "candidate_arm_id")?,
        candidate_sha256: req_str(&val, "candidate_sha256")?,
        root_arm_id: req_str(&val, "root_arm_id")?,
        root_sha256: req_str(&val, "root_sha256")?,
        selected_cf_source_arm: req_str(&val, "selected_cf_source_arm")?,
        model_label: req_str(&val, "model_label")?,
        backend_name: req_str(&val, "backend_name")?,
        device_name: req_str(&val, "device_name")?,
        zero_receiver_schema_labels: req_bool(&val, "zero_receiver_schema_labels")?,
        ground_truth_peeking: req_bool(&val, "ground_truth_peeking")?,
        cross_arm_memoization: req_bool(&val, "cross_arm_memoization")?,
        arms,
    })
}

#[derive(Clone, Debug)]
struct ArmOutcomeRow {
    cohort_index: usize,
    orig_passed: bool,
    cf_a_matched: bool,
    cf_b_matched: bool,
    per_test_orig: Vec<bool>,
}

#[derive(Clone, Debug, Default)]
struct FamilyAccum {
    passed: usize,
    compiled: usize,
    total: usize,
    tests_passed: usize,
    tests_total: usize,
    cf_a_matched: usize,
    cf_b_matched: usize,
}

#[derive(Clone, Debug)]
pub struct GradedLatentMultiHopBundle {
    pub aggregate_verdict_json: JsonValue,
    pub receipt_json: JsonValue,
    pub updated_ledger: LockboxLedger,
    pub summary_markdown: String,
}

fn compute_paired_bool_json(
    label: &str,
    a_flags: &[(usize, bool)],
    b_flags: &[(usize, bool)],
    cohort_count: usize,
    seed: u64,
) -> (JsonValue, i64, usize, usize, f64, f64, f64, f64) {
    let mut cohort_counts: Vec<PairedCounts> =
        (0..cohort_count).map(|_| PairedCounts::default()).collect();
    let mut gains = 0usize;
    let mut losses = 0usize;
    for (&(ci, a_ok), &(_, b_ok)) in a_flags.iter().zip(b_flags.iter()) {
        cohort_counts[ci].record(a_ok, b_ok);
        match (a_ok, b_ok) {
            (true, false) => gains += 1,
            (false, true) => losses += 1,
            _ => {}
        }
    }
    let cohort_discordants: Vec<(usize, usize)> = cohort_counts
        .iter()
        .map(|c| (c.candidate_only_win, c.baseline_only_win))
        .collect();
    let (_, p_strat_two_sided) = stratified_exact_convolution(&cohort_discordants);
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
    let p_mcnemar_one = if gains + losses == 0 {
        1.0
    } else {
        binom_upper_tail_half(gains, gains + losses)
    };
    let p_mcnemar_two = paired.p_two_sided;
    let mut m = BTreeMap::new();
    m.insert("comparison".into(), JsonValue::String(label.into()));
    m.insert(
        "planned".into(),
        JsonValue::Uint(paired.counts.planned as u64),
    );
    m.insert(
        "arm_a_passed".into(),
        JsonValue::Uint(paired.candidate_accepted as u64),
    );
    m.insert(
        "arm_b_passed".into(),
        JsonValue::Uint(paired.baseline_accepted as u64),
    );
    m.insert("arm_a_rate".into(), JsonValue::Float(paired.candidate_rate));
    m.insert("arm_b_rate".into(), JsonValue::Float(paired.baseline_rate));
    m.insert("gains".into(), JsonValue::Uint(gains as u64));
    m.insert("losses".into(), JsonValue::Uint(losses as u64));
    m.insert("net_gains".into(), JsonValue::Int(paired.net_gains));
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
        "p_stratified_exact_two_sided".into(),
        JsonValue::Float(p_strat_two_sided),
    );
    m.insert(
        "p_cohort_sign_flip_one_sided".into(),
        JsonValue::Float(paired.cohort_sign_flip_p_one_sided),
    );
    m.insert(
        "p_mcnemar_exact_one_sided".into(),
        JsonValue::Float(p_mcnemar_one),
    );
    m.insert(
        "p_mcnemar_exact_two_sided".into(),
        JsonValue::Float(p_mcnemar_two),
    );
    (
        JsonValue::Object(m),
        paired.net_gains,
        paired.positive_cohorts,
        paired.negative_cohorts,
        paired.stratified_exact_p_one_sided,
        p_strat_two_sided,
        p_mcnemar_one,
        p_mcnemar_two,
    )
}

fn compute_hidden_test_mcnemar_json(
    label: &str,
    a_rows: &[ArmOutcomeRow],
    b_rows: &[ArmOutcomeRow],
) -> JsonValue {
    let mut a_pass = 0usize;
    let mut b_pass = 0usize;
    let mut gains = 0usize;
    let mut losses = 0usize;
    let mut n = 0usize;
    for (ra, rb) in a_rows.iter().zip(b_rows.iter()) {
        for (&xa, &xb) in ra.per_test_orig.iter().zip(rb.per_test_orig.iter()) {
            n += 1;
            if xa {
                a_pass += 1;
            }
            if xb {
                b_pass += 1;
            }
            match (xa, xb) {
                (true, false) => gains += 1,
                (false, true) => losses += 1,
                _ => {}
            }
        }
    }
    let disc = gains + losses;
    let p_mcnemar_one = if disc == 0 {
        1.0
    } else {
        binom_upper_tail_half(gains, disc)
    };
    let p_mcnemar_two = if disc == 0 {
        1.0
    } else {
        (2.0 * binom_upper_tail_half(gains.max(losses), disc)).min(1.0)
    };
    let mut m = BTreeMap::new();
    m.insert("comparison".into(), JsonValue::String(label.into()));
    m.insert("n".into(), JsonValue::Uint(n as u64));
    m.insert("arm_a_passed".into(), JsonValue::Uint(a_pass as u64));
    m.insert("arm_b_passed".into(), JsonValue::Uint(b_pass as u64));
    m.insert(
        "arm_a_rate".into(),
        JsonValue::Float(a_pass as f64 / n.max(1) as f64),
    );
    m.insert(
        "arm_b_rate".into(),
        JsonValue::Float(b_pass as f64 / n.max(1) as f64),
    );
    m.insert("gains".into(), JsonValue::Uint(gains as u64));
    m.insert("losses".into(), JsonValue::Uint(losses as u64));
    m.insert(
        "net_gains".into(),
        JsonValue::Int(gains as i64 - losses as i64),
    );
    m.insert(
        "p_mcnemar_exact_one_sided".into(),
        JsonValue::Float(p_mcnemar_one),
    );
    m.insert(
        "p_mcnemar_exact_two_sided".into(),
        JsonValue::Float(p_mcnemar_two),
    );
    JsonValue::Object(m)
}

pub fn grade_latent_multihop_submission(
    manifest: &LatentMultiHopManifest,
    sealed: &BTreeMap<String, SealedLatentMultiHopContract>,
    submission: &LatentMultiHopSubmission,
    submission_sha256: &str,
    ledger: &LockboxLedger,
    consumed_at: &str,
) -> Result<GradedLatentMultiHopBundle, String> {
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
    if submission.ground_truth_peeking {
        return Err("submission reports ground_truth_peeking = true; refused".into());
    }
    if submission.cross_arm_memoization {
        return Err("submission reports cross_arm_memoization = true; refused".into());
    }

    // Strict single-use lockbox enforcement!
    if ledger.is_consumed(&manifest.lockbox_id)
        || ledger
            .consumed_population(&manifest.population_id)
            .is_some()
    {
        return Err(format!(
            "E_LOCKBOX_REPLAY_REFUSED: single-use lockbox `{}` has ALREADY been consumed; 2nd replay refused",
            manifest.lockbox_id
        ));
    }
    if !ledger.is_sealed(&manifest.lockbox_id) {
        return Err(format!(
            "lockbox `{}` is not in `sealed` state in ledger",
            manifest.lockbox_id
        ));
    }

    // Require all 8 mandatory arms (`v1` for Wave Z7, `v2` for Wave Z10, or `v3` for Wave Z11).
    let version = lockbox_version(&manifest.lockbox_id);
    let required_arms = match version {
        LockboxVersion::V1 => &REQUIRED_ARM_IDS,
        LockboxVersion::V2 => &REQUIRED_ARM_IDS_V2,
        LockboxVersion::V3 => &REQUIRED_ARM_IDS_V3,
    };
    let submitted_ids: BTreeSet<&str> = submission.arms.iter().map(|a| a.arm_id.as_str()).collect();
    for &req_arm in required_arms {
        if !submitted_ids.contains(req_arm) {
            return Err(format!("submission missing required arm `{req_arm}`"));
        }
    }

    let mut arm_outcomes: BTreeMap<String, Vec<ArmOutcomeRow>> = BTreeMap::new();
    let mut arm_summaries: Vec<JsonValue> = Vec::with_capacity(submission.arms.len());
    let mut arm_stats_map: BTreeMap<String, (usize, usize, usize, usize, f64, f64)> =
        BTreeMap::new();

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
        let mut compiled_ok = 0usize;
        let mut exact_orig_passed = 0usize;
        let mut cf_hop_a_exact_matched = 0usize;
        let mut cf_hop_b_exact_matched = 0usize;
        let mut test_cases_passed = 0usize;
        let mut total_test_cases = 0usize;
        let mut per_family: BTreeMap<String, FamilyAccum> = BTreeMap::new();
        let mut cohort_passed = [0usize; COHORT_COUNT];
        let mut cohort_total = [0usize; COHORT_COUNT];
        let mut total_h1_toks = 0usize;
        let mut total_h2_toks = 0usize;
        let mut total_h1_bytes = 0usize;
        let mut total_h2_bytes = 0usize;
        let mut total_dsl_toks = 0usize;
        let mut total_gpu_calls = 0usize;
        let mut h1_ms_sum = 0.0f64;
        let mut h2_ms_sum = 0.0f64;
        let mut ingest_ms_sum = 0.0f64;
        let mut decode_ms_sum = 0.0f64;
        let mut h1_err_sum = 0.0f64;
        let mut h2_err_sum = 0.0f64;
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

            total_test_cases += c.hidden_tests.len();
            let (is_compiled, orig_ok, cf_a_ok, cf_b_ok, tc_ok, per_tc_flags) =
                match parse_dsl_program(&r.dsl_source, &c.param_names) {
                    Ok(prog) => {
                        let mut orig_hits = 0usize;
                        let mut cf_a_hits = 0usize;
                        let mut cf_b_hits = 0usize;
                        let mut flags = Vec::with_capacity(c.hidden_tests.len());
                        for ht in &c.hidden_tests {
                            let mut hit = false;
                            if let Ok(got) = execute_dsl_program(&prog, ht.args) {
                                if got == ht.expected_orig {
                                    orig_hits += 1;
                                    hit = true;
                                }
                                if got == ht.expected_cf_a {
                                    cf_a_hits += 1;
                                }
                                if got == ht.expected_cf_b {
                                    cf_b_hits += 1;
                                }
                            }
                            flags.push(hit);
                        }
                        (
                            true,
                            orig_hits == c.hidden_tests.len(),
                            cf_a_hits == c.hidden_tests.len(),
                            cf_b_hits == c.hidden_tests.len(),
                            orig_hits,
                            flags,
                        )
                    }
                    Err(_) => (
                        false,
                        false,
                        false,
                        false,
                        0,
                        vec![false; c.hidden_tests.len()],
                    ),
                };

            if is_compiled {
                compiled_ok += 1;
            }
            if orig_ok {
                exact_orig_passed += 1;
                cohort_passed[c.cohort_index] += 1;
            }
            cohort_total[c.cohort_index] += 1;
            if cf_a_ok {
                cf_hop_a_exact_matched += 1;
            }
            if cf_b_ok {
                cf_hop_b_exact_matched += 1;
            }
            test_cases_passed += tc_ok;

            total_h1_toks += r.hop1_comm_tokens;
            total_h2_toks += r.hop2_comm_tokens;
            total_h1_bytes += r.hop1_wire_bytes;
            total_h2_bytes += r.hop2_wire_bytes;
            total_dsl_toks += r.generated_dsl_tokens;
            total_gpu_calls += r.gpu_calls;
            h1_ms_sum += r.hop1_compose_ms;
            h2_ms_sum += r.hop2_compose_ms;
            ingest_ms_sum += r.ingest_ms;
            decode_ms_sum += r.decode_ms;
            h1_err_sum += r.hop1_quant_rel_l2_err;
            h2_err_sum += r.hop2_quant_rel_l2_err;

            let frow = per_family.entry(c.family.clone()).or_default();
            frow.total += 1;
            frow.tests_total += c.hidden_tests.len();
            frow.tests_passed += tc_ok;
            if is_compiled {
                frow.compiled += 1;
            }
            if orig_ok {
                frow.passed += 1;
            }
            if cf_a_ok {
                frow.cf_a_matched += 1;
            }
            if cf_b_ok {
                frow.cf_b_matched += 1;
            }

            ordered_outcomes.push((
                r.task_id.clone(),
                ArmOutcomeRow {
                    cohort_index: c.cohort_index,
                    orig_passed: orig_ok,
                    cf_a_matched: cf_a_ok,
                    cf_b_matched: cf_b_ok,
                    per_test_orig: per_tc_flags,
                },
            ));
        }

        ordered_outcomes.sort_by(|a, b| a.0.cmp(&b.0));
        arm_outcomes.insert(
            arm.arm_id.clone(),
            ordered_outcomes.into_iter().map(|(_, row)| row).collect(),
        );

        let n = sealed.len().max(1) as f64;
        let mean_h1_ms = h1_ms_sum / n;
        let mean_h2_ms = h2_ms_sum / n;
        let mean_compose_ms = mean_h1_ms + mean_h2_ms;
        let mean_ingest_ms = ingest_ms_sum / n;
        let mean_decode_ms = decode_ms_sum / n;
        let mean_e2e_ms = mean_compose_ms + mean_ingest_ms + mean_decode_ms;
        arm_stats_map.insert(
            arm.arm_id.clone(),
            (
                exact_orig_passed,
                test_cases_passed,
                cf_hop_a_exact_matched,
                cf_hop_b_exact_matched,
                mean_compose_ms,
                mean_e2e_ms,
            ),
        );

        let mut family_rows = Vec::with_capacity(ALL_FAMILIES.len());
        for fam_name in ALL_FAMILIES {
            if let Some(acc) = per_family.get(fam_name) {
                let mut fm = BTreeMap::new();
                fm.insert("family".into(), JsonValue::String(fam_name.into()));
                fm.insert("compiled_ok".into(), JsonValue::Uint(acc.compiled as u64));
                fm.insert("passed".into(), JsonValue::Uint(acc.passed as u64));
                fm.insert("total".into(), JsonValue::Uint(acc.total as u64));
                fm.insert(
                    "pass_rate".into(),
                    JsonValue::Float(acc.passed as f64 / acc.total.max(1) as f64),
                );
                fm.insert(
                    "test_cases_passed".into(),
                    JsonValue::Uint(acc.tests_passed as u64),
                );
                fm.insert(
                    "total_test_cases".into(),
                    JsonValue::Uint(acc.tests_total as u64),
                );
                fm.insert(
                    "cf_hop_a_exact_matched".into(),
                    JsonValue::Uint(acc.cf_a_matched as u64),
                );
                fm.insert(
                    "cf_hop_b_exact_matched".into(),
                    JsonValue::Uint(acc.cf_b_matched as u64),
                );
                family_rows.push(JsonValue::Object(fm));
            }
        }

        let mut cohort_rows = Vec::with_capacity(COHORT_COUNT);
        for ci in 0..COHORT_COUNT {
            let mut cm = BTreeMap::new();
            cm.insert("cohort_index".into(), JsonValue::Uint(ci as u64));
            cm.insert("passed".into(), JsonValue::Uint(cohort_passed[ci] as u64));
            cm.insert("total".into(), JsonValue::Uint(cohort_total[ci] as u64));
            cohort_rows.push(JsonValue::Object(cm));
        }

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
            "zero_receiver_schema_labels".into(),
            JsonValue::Bool(arm.zero_receiver_schema_labels),
        );
        am.insert("compiled_ok".into(), JsonValue::Uint(compiled_ok as u64));
        am.insert(
            "compile_rate".into(),
            JsonValue::Float(compiled_ok as f64 / n),
        );
        am.insert(
            "exact_all_tests_passed".into(),
            JsonValue::Uint(exact_orig_passed as u64),
        );
        am.insert("total".into(), JsonValue::Uint(sealed.len() as u64));
        am.insert(
            "exact_pass_rate".into(),
            JsonValue::Float(exact_orig_passed as f64 / n),
        );
        am.insert(
            "test_cases_passed".into(),
            JsonValue::Uint(test_cases_passed as u64),
        );
        am.insert(
            "total_test_cases".into(),
            JsonValue::Uint(total_test_cases as u64),
        );
        am.insert(
            "test_case_pass_rate".into(),
            JsonValue::Float(test_cases_passed as f64 / total_test_cases.max(1) as f64),
        );
        am.insert(
            "cf_hop_a_exact_matched".into(),
            JsonValue::Uint(cf_hop_a_exact_matched as u64),
        );
        am.insert(
            "cf_hop_a_exact_match_rate".into(),
            JsonValue::Float(cf_hop_a_exact_matched as f64 / n),
        );
        am.insert(
            "cf_hop_b_exact_matched".into(),
            JsonValue::Uint(cf_hop_b_exact_matched as u64),
        );
        am.insert(
            "cf_hop_b_exact_match_rate".into(),
            JsonValue::Float(cf_hop_b_exact_matched as f64 / n),
        );
        am.insert(
            "mean_hop1_comm_tokens".into(),
            JsonValue::Float(total_h1_toks as f64 / n),
        );
        am.insert(
            "mean_hop2_comm_tokens".into(),
            JsonValue::Float(total_h2_toks as f64 / n),
        );
        am.insert(
            "mean_total_comm_tokens".into(),
            JsonValue::Float((total_h1_toks + total_h2_toks) as f64 / n),
        );
        am.insert(
            "mean_hop1_wire_bytes".into(),
            JsonValue::Float(total_h1_bytes as f64 / n),
        );
        am.insert(
            "mean_hop2_wire_bytes".into(),
            JsonValue::Float(total_h2_bytes as f64 / n),
        );
        am.insert(
            "mean_total_wire_bytes".into(),
            JsonValue::Float((total_h1_bytes + total_h2_bytes) as f64 / n),
        );
        am.insert(
            "mean_generated_dsl_tokens".into(),
            JsonValue::Float(total_dsl_toks as f64 / n),
        );
        am.insert("mean_hop1_compose_ms".into(), JsonValue::Float(mean_h1_ms));
        am.insert("mean_hop2_compose_ms".into(), JsonValue::Float(mean_h2_ms));
        am.insert(
            "mean_total_compose_ms".into(),
            JsonValue::Float(mean_compose_ms),
        );
        am.insert("mean_ingest_ms".into(), JsonValue::Float(mean_ingest_ms));
        am.insert("mean_decode_ms".into(), JsonValue::Float(mean_decode_ms));
        am.insert("mean_end_to_end_ms".into(), JsonValue::Float(mean_e2e_ms));
        am.insert(
            "mean_hop1_quant_rel_l2_err".into(),
            JsonValue::Float(h1_err_sum / n),
        );
        am.insert(
            "mean_hop2_quant_rel_l2_err".into(),
            JsonValue::Float(h2_err_sum / n),
        );
        am.insert("gpu_calls".into(), JsonValue::Uint(total_gpu_calls as u64));
        am.insert(
            "total_wall_secs".into(),
            JsonValue::Float(arm.total_wall_secs),
        );
        am.insert("per_cohort".into(), JsonValue::Array(cohort_rows));
        am.insert("per_family".into(), JsonValue::Array(family_rows));
        arm_summaries.push(JsonValue::Object(am));
    }

    let get_orig = |arm_id: &str| -> Result<Vec<(usize, bool)>, String> {
        let rows = arm_outcomes
            .get(arm_id)
            .ok_or_else(|| format!("missing arm `{arm_id}`"))?;
        Ok(rows
            .iter()
            .map(|r| (r.cohort_index, r.orig_passed))
            .collect())
    };
    let get_cf_a = |arm_id: &str| -> Result<Vec<(usize, bool)>, String> {
        let rows = arm_outcomes
            .get(arm_id)
            .ok_or_else(|| format!("missing arm `{arm_id}`"))?;
        Ok(rows
            .iter()
            .map(|r| (r.cohort_index, r.cf_a_matched))
            .collect())
    };
    let get_cf_b = |arm_id: &str| -> Result<Vec<(usize, bool)>, String> {
        let rows = arm_outcomes
            .get(arm_id)
            .ok_or_else(|| format!("missing arm `{arm_id}`"))?;
        Ok(rows
            .iter()
            .map(|r| (r.cohort_index, r.cf_b_matched))
            .collect())
    };

    let cand_id = submission.candidate_arm_id.as_str();
    let (arm_latent_a_id, arm_latent_b_id, arm_cf_a_id, arm_cf_b_id) = match version {
        LockboxVersion::V3 => (
            ARM_Z11_LATENT_HARDPINNED_24L_256B,
            ARM_Z11_LATENT_HARDPINNED_SLEEP_26L_256B,
            ARM_Z11_LATENT_CF_HOP_A,
            ARM_Z11_LATENT_CF_HOP_B,
        ),
        LockboxVersion::V2 => (
            ARM_Z10_LATENT_Z8_FROZEN_24L_256B,
            ARM_Z10_LATENT_EGGLOG_M3_SLEEP_26L_256B,
            ARM_Z10_LATENT_CF_HOP_A,
            ARM_Z10_LATENT_CF_HOP_B,
        ),
        LockboxVersion::V1 => (
            ARM_LATENT_RELAY_INT8_256B,
            ARM_LATENT_RELAY_FP16_512B,
            ARM_LATENT_RELAY_CF_HOP_A,
            ARM_LATENT_RELAY_CF_HOP_B,
        ),
    };
    let cand_orig = get_orig(cand_id)?;
    let solo_orig = get_orig(ARM_SOLO_NO_COMM)?;
    let placebo_orig = get_orig(ARM_PLACEBO_ANCHORS)?;
    let t_zero_orig = get_orig(ARM_TEXT_ZEROSHOT_32TOK)?;
    let t_few_orig = get_orig(ARM_TEXT_FEWSHOT_STRUCTURED_32TOK)?;
    let latent_a_orig = get_orig(arm_latent_a_id)?;
    let latent_b_orig = get_orig(arm_latent_b_id)?;

    let mut comparisons = Vec::new();
    let (
        cmp_cand_solo,
        net_solo,
        pos_solo,
        neg_solo,
        p_strat_solo,
        p_strat2_solo,
        p_mc_solo,
        p_mc2_solo,
    ) = compute_paired_bool_json(
        &format!("{cand_id} vs {ARM_SOLO_NO_COMM}"),
        &cand_orig,
        &solo_orig,
        manifest.cohort_count,
        manifest.seed,
    );
    let (
        cmp_cand_placebo,
        net_plac,
        pos_plac,
        neg_plac,
        p_strat_plac,
        p_strat2_plac,
        p_mc_plac,
        p_mc2_plac,
    ) = compute_paired_bool_json(
        &format!("{cand_id} vs {ARM_PLACEBO_ANCHORS}"),
        &cand_orig,
        &placebo_orig,
        manifest.cohort_count,
        manifest.seed,
    );
    let (cmp_cand_tzero, net_tz, pos_tz, neg_tz, p_strat_tz, p_strat2_tz, p_mc_tz, p_mc2_tz) =
        compute_paired_bool_json(
            &format!("{cand_id} vs {ARM_TEXT_ZEROSHOT_32TOK}"),
            &cand_orig,
            &t_zero_orig,
            manifest.cohort_count,
            manifest.seed,
        );
    let (cmp_cand_tfew, net_tf, _pos_tf, _neg_tf, p_strat_tf, p_strat2_tf, p_mc_tf, p_mc2_tf) =
        compute_paired_bool_json(
            &format!("{cand_id} vs {ARM_TEXT_FEWSHOT_STRUCTURED_32TOK}"),
            &cand_orig,
            &t_few_orig,
            manifest.cohort_count,
            manifest.seed,
        );
    let (
        cmp_latb_lata,
        net_latb_lata,
        _,
        _,
        p_strat_latb_lata,
        p_strat2_latb_lata,
        p_mc_latb_lata,
        p_mc2_latb_lata,
    ) = compute_paired_bool_json(
        &format!("{arm_latent_b_id} vs {arm_latent_a_id}"),
        &latent_b_orig,
        &latent_a_orig,
        manifest.cohort_count,
        manifest.seed,
    );
    let (cmp_lata_solo, _, _, _, _, _, _, _) = compute_paired_bool_json(
        &format!("{arm_latent_a_id} vs {ARM_SOLO_NO_COMM}"),
        &latent_a_orig,
        &solo_orig,
        manifest.cohort_count,
        manifest.seed,
    );
    let (cmp_lata_placebo, _, _, _, _, _, _, _) = compute_paired_bool_json(
        &format!("{arm_latent_a_id} vs {ARM_PLACEBO_ANCHORS}"),
        &latent_a_orig,
        &placebo_orig,
        manifest.cohort_count,
        manifest.seed,
    );
    let (cmp_lata_tzero, _, _, _, _, _, _, _) = compute_paired_bool_json(
        &format!("{arm_latent_a_id} vs {ARM_TEXT_ZEROSHOT_32TOK}"),
        &latent_a_orig,
        &t_zero_orig,
        manifest.cohort_count,
        manifest.seed,
    );
    let (cmp_lata_tfew, _, _, _, _, _, _, _) = compute_paired_bool_json(
        &format!("{arm_latent_a_id} vs {ARM_TEXT_FEWSHOT_STRUCTURED_32TOK}"),
        &latent_a_orig,
        &t_few_orig,
        manifest.cohort_count,
        manifest.seed,
    );
    let (cmp_latb_solo, _, _, _, _, _, _, _) = compute_paired_bool_json(
        &format!("{arm_latent_b_id} vs {ARM_SOLO_NO_COMM}"),
        &latent_b_orig,
        &solo_orig,
        manifest.cohort_count,
        manifest.seed,
    );
    let (cmp_latb_placebo, _, _, _, _, _, _, _) = compute_paired_bool_json(
        &format!("{arm_latent_b_id} vs {ARM_PLACEBO_ANCHORS}"),
        &latent_b_orig,
        &placebo_orig,
        manifest.cohort_count,
        manifest.seed,
    );
    let (cmp_latb_tzero, _, _, _, _, _, _, _) = compute_paired_bool_json(
        &format!("{arm_latent_b_id} vs {ARM_TEXT_ZEROSHOT_32TOK}"),
        &latent_b_orig,
        &t_zero_orig,
        manifest.cohort_count,
        manifest.seed,
    );
    let (cmp_latb_tfew, _, _, _, _, _, _, _) = compute_paired_bool_json(
        &format!("{arm_latent_b_id} vs {ARM_TEXT_FEWSHOT_STRUCTURED_32TOK}"),
        &latent_b_orig,
        &t_few_orig,
        manifest.cohort_count,
        manifest.seed,
    );
    let (cmp_tfew_tzero, _, _, _, _, _, _, _) = compute_paired_bool_json(
        &format!("{ARM_TEXT_FEWSHOT_STRUCTURED_32TOK} vs {ARM_TEXT_ZEROSHOT_32TOK}"),
        &t_few_orig,
        &t_zero_orig,
        manifest.cohort_count,
        manifest.seed,
    );
    let (cmp_tfew_solo, _, _, _, _, _, _, _) = compute_paired_bool_json(
        &format!("{ARM_TEXT_FEWSHOT_STRUCTURED_32TOK} vs {ARM_SOLO_NO_COMM}"),
        &t_few_orig,
        &solo_orig,
        manifest.cohort_count,
        manifest.seed,
    );

    // Dual-hop counterfactual causal flip tests!
    let cf_a_arm = get_cf_a(arm_cf_a_id)?;
    let solo_cf_a = get_cf_a(ARM_SOLO_NO_COMM)?;
    let placebo_cf_a = get_cf_a(ARM_PLACEBO_ANCHORS)?;
    let cf_b_arm = get_cf_b(arm_cf_b_id)?;
    let solo_cf_b = get_cf_b(ARM_SOLO_NO_COMM)?;
    let placebo_cf_b = get_cf_b(ARM_PLACEBO_ANCHORS)?;

    let (cmp_cfa_placebo, net_cfa, _, _, p_strat_cfa, _, _, _) = compute_paired_bool_json(
        &format!("{arm_cf_a_id}(cf_a_exact) vs placebo_anchors(cf_a_exact)"),
        &cf_a_arm,
        &placebo_cf_a,
        manifest.cohort_count,
        manifest.seed,
    );
    let (cmp_cfa_solo, _, _, _, _, _, _, _) = compute_paired_bool_json(
        &format!("{arm_cf_a_id}(cf_a_exact) vs solo_no_comm(cf_a_exact)"),
        &cf_a_arm,
        &solo_cf_a,
        manifest.cohort_count,
        manifest.seed,
    );
    let (cmp_cfb_placebo, net_cfb, _, _, p_strat_cfb, _, _, _) = compute_paired_bool_json(
        &format!("{arm_cf_b_id}(cf_b_exact) vs placebo_anchors(cf_b_exact)"),
        &cf_b_arm,
        &placebo_cf_b,
        manifest.cohort_count,
        manifest.seed,
    );
    let (cmp_cfb_solo, _, _, _, _, _, _, _) = compute_paired_bool_json(
        &format!("{arm_cf_b_id}(cf_b_exact) vs solo_no_comm(cf_b_exact)"),
        &cf_b_arm,
        &solo_cf_b,
        manifest.cohort_count,
        manifest.seed,
    );

    comparisons.extend([
        cmp_cand_solo,
        cmp_cand_placebo,
        cmp_cand_tzero,
        cmp_cand_tfew,
        cmp_latb_lata,
        cmp_lata_solo,
        cmp_lata_placebo,
        cmp_lata_tzero,
        cmp_lata_tfew,
        cmp_latb_solo,
        cmp_latb_placebo,
        cmp_latb_tzero,
        cmp_latb_tfew,
        cmp_tfew_tzero,
        cmp_tfew_solo,
        cmp_cfa_placebo,
        cmp_cfa_solo,
        cmp_cfb_placebo,
        cmp_cfb_solo,
    ]);

    // Hidden-test-level (N = 160) exact paired McNemar contrasts!
    let cand_rows = &arm_outcomes[cand_id];
    let mut hidden_test_comparisons = vec![
        compute_hidden_test_mcnemar_json(
            &format!("hidden_tests: {cand_id} vs {ARM_SOLO_NO_COMM}"),
            cand_rows,
            &arm_outcomes[ARM_SOLO_NO_COMM],
        ),
        compute_hidden_test_mcnemar_json(
            &format!("hidden_tests: {cand_id} vs {ARM_PLACEBO_ANCHORS}"),
            cand_rows,
            &arm_outcomes[ARM_PLACEBO_ANCHORS],
        ),
        compute_hidden_test_mcnemar_json(
            &format!("hidden_tests: {cand_id} vs {ARM_TEXT_ZEROSHOT_32TOK}"),
            cand_rows,
            &arm_outcomes[ARM_TEXT_ZEROSHOT_32TOK],
        ),
        compute_hidden_test_mcnemar_json(
            &format!("hidden_tests: {cand_id} vs {ARM_TEXT_FEWSHOT_STRUCTURED_32TOK}"),
            cand_rows,
            &arm_outcomes[ARM_TEXT_FEWSHOT_STRUCTURED_32TOK],
        ),
        compute_hidden_test_mcnemar_json(
            &format!("hidden_tests: {arm_latent_b_id} vs {arm_latent_a_id}"),
            &arm_outcomes[arm_latent_b_id],
            &arm_outcomes[arm_latent_a_id],
        ),
    ];

    // Optional V3 9th paired control arm: Z10-style unpinned `alpha_res in {0.0, 1.0}` control!
    struct V3UnpinnedMetrics {
        net_hp24: i64,
        ps1_hp24: f64,
        ps2_hp24: f64,
        pm1_hp24: f64,
        pm2_hp24: f64,
        net_hp26: i64,
        ps1_hp26: f64,
        ps2_hp26: f64,
        pm1_hp26: f64,
        pm2_hp26: f64,
        verdict: &'static str,
    }
    let mut v3_unpinned_metrics: Option<V3UnpinnedMetrics> = None;
    if version == LockboxVersion::V3
        && arm_outcomes.contains_key(ARM_Z11_LATENT_UNPINNED_ALPHA_CTRL_24L_256B)
    {
        let unpinned_orig = get_orig(ARM_Z11_LATENT_UNPINNED_ALPHA_CTRL_24L_256B)?;
        let (
            cmp_hp24_unpin,
            net_hp24_unpin,
            _,
            _,
            p_strat_hp24_unpin,
            p_strat2_hp24_unpin,
            p_mc_hp24_unpin,
            p_mc2_hp24_unpin,
        ) = compute_paired_bool_json(
            &format!("{arm_latent_a_id} vs {ARM_Z11_LATENT_UNPINNED_ALPHA_CTRL_24L_256B}"),
            &latent_a_orig,
            &unpinned_orig,
            manifest.cohort_count,
            manifest.seed,
        );
        let (
            cmp_hp26_unpin,
            net_hp26_unpin,
            _,
            _,
            p_strat_hp26_unpin,
            p_strat2_hp26_unpin,
            p_mc_hp26_unpin,
            p_mc2_hp26_unpin,
        ) = compute_paired_bool_json(
            &format!("{arm_latent_b_id} vs {ARM_Z11_LATENT_UNPINNED_ALPHA_CTRL_24L_256B}"),
            &latent_b_orig,
            &unpinned_orig,
            manifest.cohort_count,
            manifest.seed,
        );
        comparisons.push(cmp_hp24_unpin);
        comparisons.push(cmp_hp26_unpin);
        hidden_test_comparisons.push(compute_hidden_test_mcnemar_json(
            &format!(
                "hidden_tests: {arm_latent_a_id} vs {ARM_Z11_LATENT_UNPINNED_ALPHA_CTRL_24L_256B}"
            ),
            &arm_outcomes[arm_latent_a_id],
            &arm_outcomes[ARM_Z11_LATENT_UNPINNED_ALPHA_CTRL_24L_256B],
        ));
        hidden_test_comparisons.push(compute_hidden_test_mcnemar_json(
            &format!(
                "hidden_tests: {arm_latent_b_id} vs {ARM_Z11_LATENT_UNPINNED_ALPHA_CTRL_24L_256B}"
            ),
            &arm_outcomes[arm_latent_b_id],
            &arm_outcomes[ARM_Z11_LATENT_UNPINNED_ALPHA_CTRL_24L_256B],
        ));
        let hardpin_verdict = if net_hp24_unpin > 0 && p_strat_hp24_unpin < 0.05 {
            "HARDPIN_SIGNIFICANTLY_BEATS_UNPINNED"
        } else if net_hp24_unpin > 0 {
            "HARDPIN_IMPROVES_OVER_UNPINNED"
        } else if net_hp24_unpin == 0 {
            "HARDPIN_MATCHES_UNPINNED"
        } else {
            "UNPINNED_HIGHER_THAN_HARDPIN"
        };
        v3_unpinned_metrics = Some(V3UnpinnedMetrics {
            net_hp24: net_hp24_unpin,
            ps1_hp24: p_strat_hp24_unpin,
            ps2_hp24: p_strat2_hp24_unpin,
            pm1_hp24: p_mc_hp24_unpin,
            pm2_hp24: p_mc2_hp24_unpin,
            net_hp26: net_hp26_unpin,
            ps1_hp26: p_strat_hp26_unpin,
            ps2_hp26: p_strat2_hp26_unpin,
            pm1_hp26: p_mc_hp26_unpin,
            pm2_hp26: p_mc2_hp26_unpin,
            verdict: hardpin_verdict,
        });
    }

    let text_fewshot_verdict = if net_tf > 0 && p_strat_tf < 0.05 {
        "LATENT_BEATS_FEWSHOT_TEXT"
    } else if net_tf >= 0 {
        "LATENT_MATCHES_OR_EXCEEDS_FEWSHOT_TEXT"
    } else {
        "FEWSHOT_TEXT_HIGHER_ACCURACY"
    };

    let compounding_verdict = match version {
        LockboxVersion::V2 | LockboxVersion::V3 => {
            if net_latb_lata > 0 && p_mc_latb_lata < 0.05 {
                "SLEEP_COMPOUNDS_SIGNIFICANTLY_OVER_FROZEN_24L"
            } else if net_latb_lata > 0 {
                "SLEEP_IMPROVES_OVER_FROZEN_24L"
            } else if net_latb_lata == 0 {
                "SLEEP_MATCHES_FROZEN_24L"
            } else {
                "FROZEN_24L_HIGHER_THAN_SLEEP_26L"
            }
        }
        LockboxVersion::V1 => "N_A_V1",
    };

    let decision = if net_solo > 0
        && p_strat_solo < 0.005
        && pos_solo >= 3
        && neg_solo == 0
        && net_plac > 0
        && p_strat_plac < 0.005
        && pos_plac >= 3
        && neg_plac == 0
        && net_tz > 0
        && p_strat_tz < 0.005
        && pos_tz >= 3
        && neg_tz == 0
        && net_cfa > 0
        && p_strat_cfa < 0.005
        && net_cfb > 0
        && p_strat_cfb < 0.005
    {
        "ADVANCE_BLIND_LOCKBOX"
    } else {
        "NO_ADVANCE"
    };

    let cand_stats = arm_stats_map[cand_id];
    let lata_stats = arm_stats_map[arm_latent_a_id];
    let latb_stats = arm_stats_map[arm_latent_b_id];
    let tzero_stats = arm_stats_map[ARM_TEXT_ZEROSHOT_32TOK];
    let tfew_stats = arm_stats_map[ARM_TEXT_FEWSHOT_STRUCTURED_32TOK];
    let solo_stats = arm_stats_map[ARM_SOLO_NO_COMM];
    let plac_stats = arm_stats_map[ARM_PLACEBO_ANCHORS];
    let cfa_stats = arm_stats_map[arm_cf_a_id];
    let cfb_stats = arm_stats_map[arm_cf_b_id];

    let safe_ratio = |num: f64, den: f64| if den > 1e-6 { num / den } else { 0.0 };

    let mut verdict_obj = BTreeMap::new();
    verdict_obj.insert(
        "schema_version".into(),
        JsonValue::String(LATENT_MULTIHOP_VERDICT_SCHEMA.into()),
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
        "text_fewshot_verdict".into(),
        JsonValue::String(text_fewshot_verdict.into()),
    );
    if matches!(version, LockboxVersion::V2 | LockboxVersion::V3) {
        verdict_obj.insert(
            "compounding_verdict".into(),
            JsonValue::String(compounding_verdict.into()),
        );
    }
    if let Some(ref um) = v3_unpinned_metrics {
        verdict_obj.insert(
            "hardpin_lift_verdict".into(),
            JsonValue::String(um.verdict.into()),
        );
    }
    verdict_obj.insert("consumed_at".into(), JsonValue::String(consumed_at.into()));
    verdict_obj.insert(
        "eval_suite_sha256".into(),
        JsonValue::String(manifest.eval_suite_sha256.clone()),
    );
    verdict_obj.insert(
        "disjoint_from_wave_z6_eval".into(),
        JsonValue::Bool(manifest.eval_suite_sha256 != WAVE_Z6_EVAL_SUITE_SHA256),
    );
    if matches!(version, LockboxVersion::V2 | LockboxVersion::V3) {
        verdict_obj.insert(
            "disjoint_from_wave_z7_v1_eval".into(),
            JsonValue::Bool(manifest.eval_suite_sha256 != WAVE_Z7_V1_EVAL_SUITE_SHA256),
        );
    }
    if version == LockboxVersion::V3 {
        verdict_obj.insert(
            "disjoint_from_wave_z10_v2_eval".into(),
            JsonValue::Bool(manifest.eval_suite_sha256 != WAVE_Z10_V2_EVAL_SUITE_SHA256),
        );
    }
    verdict_obj.insert(
        "tuple_parity".into(),
        JsonValue::String(manifest.tuple_parity.clone()),
    );
    verdict_obj.insert(
        "model_label".into(),
        JsonValue::String(submission.model_label.clone()),
    );
    verdict_obj.insert(
        "backend_name".into(),
        JsonValue::String(submission.backend_name.clone()),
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
        "root_arm_id".into(),
        JsonValue::String(submission.root_arm_id.clone()),
    );
    verdict_obj.insert(
        "selected_cf_source_arm".into(),
        JsonValue::String(submission.selected_cf_source_arm.clone()),
    );
    verdict_obj.insert(
        "zero_receiver_schema_labels".into(),
        JsonValue::Bool(submission.zero_receiver_schema_labels),
    );
    verdict_obj.insert(
        "ground_truth_peeking".into(),
        JsonValue::Bool(submission.ground_truth_peeking),
    );
    verdict_obj.insert(
        "cross_arm_memoization".into(),
        JsonValue::Bool(submission.cross_arm_memoization),
    );
    verdict_obj.insert(
        "total_episodes".into(),
        JsonValue::Uint(manifest.total_episodes as u64),
    );
    verdict_obj.insert(
        "total_hidden_tests".into(),
        JsonValue::Uint(manifest.total_hidden_tests as u64),
    );
    verdict_obj.insert(
        "primary_p_strat_vs_solo".into(),
        JsonValue::Float(p_strat_solo),
    );
    verdict_obj.insert(
        "primary_p_strat_two_sided_vs_solo".into(),
        JsonValue::Float(p_strat2_solo),
    );
    verdict_obj.insert(
        "primary_p_mcnemar_vs_solo".into(),
        JsonValue::Float(p_mc_solo),
    );
    verdict_obj.insert(
        "primary_p_mcnemar_two_sided_vs_solo".into(),
        JsonValue::Float(p_mc2_solo),
    );
    verdict_obj.insert(
        "primary_p_strat_vs_placebo".into(),
        JsonValue::Float(p_strat_plac),
    );
    verdict_obj.insert(
        "primary_p_strat_two_sided_vs_placebo".into(),
        JsonValue::Float(p_strat2_plac),
    );
    verdict_obj.insert(
        "primary_p_mcnemar_vs_placebo".into(),
        JsonValue::Float(p_mc_plac),
    );
    verdict_obj.insert(
        "primary_p_mcnemar_two_sided_vs_placebo".into(),
        JsonValue::Float(p_mc2_plac),
    );
    verdict_obj.insert(
        "primary_p_strat_vs_text_zeroshot".into(),
        JsonValue::Float(p_strat_tz),
    );
    verdict_obj.insert(
        "primary_p_strat_two_sided_vs_text_zeroshot".into(),
        JsonValue::Float(p_strat2_tz),
    );
    verdict_obj.insert(
        "primary_p_mcnemar_vs_text_zeroshot".into(),
        JsonValue::Float(p_mc_tz),
    );
    verdict_obj.insert(
        "primary_p_mcnemar_two_sided_vs_text_zeroshot".into(),
        JsonValue::Float(p_mc2_tz),
    );
    verdict_obj.insert(
        "primary_p_strat_vs_text_fewshot".into(),
        JsonValue::Float(p_strat_tf),
    );
    verdict_obj.insert(
        "primary_p_strat_two_sided_vs_text_fewshot".into(),
        JsonValue::Float(p_strat2_tf),
    );
    verdict_obj.insert(
        "primary_p_mcnemar_vs_text_fewshot".into(),
        JsonValue::Float(p_mc_tf),
    );
    verdict_obj.insert(
        "primary_p_mcnemar_two_sided_vs_text_fewshot".into(),
        JsonValue::Float(p_mc2_tf),
    );
    match version {
        LockboxVersion::V3 => {
            verdict_obj.insert(
                "z11_sleep_vs_hardpinned_24l_net_gains".into(),
                JsonValue::Int(net_latb_lata),
            );
            verdict_obj.insert(
                "z11_sleep_vs_hardpinned_24l_p_strat_one_sided".into(),
                JsonValue::Float(p_strat_latb_lata),
            );
            verdict_obj.insert(
                "z11_sleep_vs_hardpinned_24l_p_strat_two_sided".into(),
                JsonValue::Float(p_strat2_latb_lata),
            );
            verdict_obj.insert(
                "z11_sleep_vs_hardpinned_24l_p_mcnemar_one_sided".into(),
                JsonValue::Float(p_mc_latb_lata),
            );
            verdict_obj.insert(
                "z11_sleep_vs_hardpinned_24l_p_mcnemar_two_sided".into(),
                JsonValue::Float(p_mc2_latb_lata),
            );
            if let Some(ref um) = v3_unpinned_metrics {
                verdict_obj.insert(
                    "z11_hardpinned_24l_vs_unpinned_ctrl_net_gains".into(),
                    JsonValue::Int(um.net_hp24),
                );
                verdict_obj.insert(
                    "z11_hardpinned_24l_vs_unpinned_ctrl_p_strat_one_sided".into(),
                    JsonValue::Float(um.ps1_hp24),
                );
                verdict_obj.insert(
                    "z11_hardpinned_24l_vs_unpinned_ctrl_p_strat_two_sided".into(),
                    JsonValue::Float(um.ps2_hp24),
                );
                verdict_obj.insert(
                    "z11_hardpinned_24l_vs_unpinned_ctrl_p_mcnemar_one_sided".into(),
                    JsonValue::Float(um.pm1_hp24),
                );
                verdict_obj.insert(
                    "z11_hardpinned_24l_vs_unpinned_ctrl_p_mcnemar_two_sided".into(),
                    JsonValue::Float(um.pm2_hp24),
                );
                verdict_obj.insert(
                    "z11_sleep_26l_vs_unpinned_ctrl_net_gains".into(),
                    JsonValue::Int(um.net_hp26),
                );
                verdict_obj.insert(
                    "z11_sleep_26l_vs_unpinned_ctrl_p_strat_one_sided".into(),
                    JsonValue::Float(um.ps1_hp26),
                );
                verdict_obj.insert(
                    "z11_sleep_26l_vs_unpinned_ctrl_p_strat_two_sided".into(),
                    JsonValue::Float(um.ps2_hp26),
                );
                verdict_obj.insert(
                    "z11_sleep_26l_vs_unpinned_ctrl_p_mcnemar_one_sided".into(),
                    JsonValue::Float(um.pm1_hp26),
                );
                verdict_obj.insert(
                    "z11_sleep_26l_vs_unpinned_ctrl_p_mcnemar_two_sided".into(),
                    JsonValue::Float(um.pm2_hp26),
                );
            }
        }
        LockboxVersion::V2 => {
            verdict_obj.insert("z10_vs_z8_net_gains".into(), JsonValue::Int(net_latb_lata));
            verdict_obj.insert(
                "z10_vs_z8_p_strat_one_sided".into(),
                JsonValue::Float(p_strat_latb_lata),
            );
            verdict_obj.insert(
                "z10_vs_z8_p_strat_two_sided".into(),
                JsonValue::Float(p_strat2_latb_lata),
            );
            verdict_obj.insert(
                "z10_vs_z8_p_mcnemar_one_sided".into(),
                JsonValue::Float(p_mc_latb_lata),
            );
            verdict_obj.insert(
                "z10_vs_z8_p_mcnemar_two_sided".into(),
                JsonValue::Float(p_mc2_latb_lata),
            );
        }
        LockboxVersion::V1 => {
            verdict_obj.insert(
                "fp16_vs_int8_net_gains".into(),
                JsonValue::Int(net_latb_lata),
            );
            verdict_obj.insert(
                "fp16_vs_int8_p_strat".into(),
                JsonValue::Float(p_strat_latb_lata),
            );
        }
    }
    verdict_obj.insert(
        "cf_hop_a_vs_placebo_p_strat".into(),
        JsonValue::Float(p_strat_cfa),
    );
    verdict_obj.insert(
        "cf_hop_b_vs_placebo_p_strat".into(),
        JsonValue::Float(p_strat_cfb),
    );
    verdict_obj.insert(
        "compose_speedup_candidate_vs_text_zeroshot".into(),
        JsonValue::Float(safe_ratio(tzero_stats.4, cand_stats.4)),
    );
    verdict_obj.insert(
        "compose_speedup_candidate_vs_text_fewshot".into(),
        JsonValue::Float(safe_ratio(tfew_stats.4, cand_stats.4)),
    );
    verdict_obj.insert(
        "e2e_speedup_candidate_vs_text_fewshot".into(),
        JsonValue::Float(safe_ratio(tfew_stats.5, cand_stats.5)),
    );
    verdict_obj.insert("arms".into(), JsonValue::Array(arm_summaries));
    verdict_obj.insert("paired_comparisons".into(), JsonValue::Array(comparisons));
    verdict_obj.insert(
        "hidden_test_comparisons".into(),
        JsonValue::Array(hidden_test_comparisons),
    );
    let aggregate_verdict_json = JsonValue::Object(verdict_obj);
    let verdict_sha = sha256_hex(crate::json::to_pretty_string(&aggregate_verdict_json).as_bytes());

    let mut receipt_obj = BTreeMap::new();
    receipt_obj.insert(
        "schema_version".into(),
        JsonValue::String(LATENT_MULTIHOP_RECEIPT_SCHEMA.into()),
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
    receipt_obj.insert(
        "text_fewshot_verdict".into(),
        JsonValue::String(text_fewshot_verdict.into()),
    );
    if matches!(version, LockboxVersion::V2 | LockboxVersion::V3) {
        receipt_obj.insert(
            "compounding_verdict".into(),
            JsonValue::String(compounding_verdict.into()),
        );
    }
    if let Some(ref um) = v3_unpinned_metrics {
        receipt_obj.insert(
            "hardpin_lift_verdict".into(),
            JsonValue::String(um.verdict.into()),
        );
    }
    receipt_obj.insert("consumed_at".into(), JsonValue::String(consumed_at.into()));
    receipt_obj.insert(
        "eval_suite_sha256".into(),
        JsonValue::String(manifest.eval_suite_sha256.clone()),
    );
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

    let unpinned_md_line = if let Some(unp_stats) =
        arm_stats_map.get(ARM_Z11_LATENT_UNPINNED_ALPHA_CTRL_24L_256B)
    {
        format!(
            "  - `{ARM_Z11_LATENT_UNPINNED_ALPHA_CTRL_24L_256B}`: {}/32 ({}/160 tests, compose {:.1} ms)\n",
            unp_stats.0, unp_stats.1, unp_stats.4
        )
    } else {
        String::new()
    };
    let unpinned_p_line = if let Some(ref um) = v3_unpinned_metrics {
        format!(
            "  - `{arm_latent_a_id}` vs `{ARM_Z11_LATENT_UNPINNED_ALPHA_CTRL_24L_256B}` ({}): net={:+}, p_strat_1={:.3e} (2s={:.3e}), p_mc_1={:.3e} (2s={:.3e})\n\
             - `{arm_latent_b_id}` vs `{ARM_Z11_LATENT_UNPINNED_ALPHA_CTRL_24L_256B}`: net={:+}, p_strat_1={:.3e} (2s={:.3e}), p_mc_1={:.3e} (2s={:.3e})\n",
            um.verdict,
            um.net_hp24,
            um.ps1_hp24,
            um.ps2_hp24,
            um.pm1_hp24,
            um.pm2_hp24,
            um.net_hp26,
            um.ps1_hp26,
            um.ps2_hp26,
            um.pm1_hp26,
            um.pm2_hp26,
        )
    } else {
        String::new()
    };

    let summary_markdown = format!(
        "# Blind Single-Use Lockbox Verdict: `{}`\n\n\
         - **Decision:** `{decision}` (`text_fewshot_verdict = {text_fewshot_verdict}`, `compounding_verdict = {compounding_verdict}`)\n\
         - **Attempt:** `{}` | **Model:** `{}` | **Device:** `{}`\n\
         - **Pre-selected candidate arm:** `{cand_id}` (CF source: `{}`)\n\
         - **Exact Task Pass Rates (`N = 32`, `160` hidden VM tests):**\n\
           - `solo_no_comm`: {}/32 ({}/160 tests)\n\
           - `placebo_anchors`: {}/32 ({}/160 tests)\n\
           - `text_zeroshot_32tok`: {}/32 ({}/160 tests, compose {:.1} ms)\n\
           - `text_fewshot_structured_32tok`: {}/32 ({}/160 tests, compose {:.1} ms)\n\
         {unpinned_md_line}\
           - `{arm_latent_a_id}`: {}/32 ({}/160 tests, compose {:.1} ms)\n\
           - `{arm_latent_b_id}`: {}/32 ({}/160 tests, compose {:.1} ms)\n\
           - `{arm_cf_a_id}`: {}/32 exact CF-A flips ({}/32 orig)\n\
           - `{arm_cf_b_id}`: {}/32 exact CF-B flips ({}/32 orig)\n\
         - **Exact 1-Sided & 2-Sided Stratified / McNemar p-values:**\n\
           - `{cand_id}` vs `solo_no_comm`: p_strat_1={p_strat_solo:.3e} (2s={p_strat2_solo:.3e}), p_mc_1={p_mc_solo:.3e} (2s={p_mc2_solo:.3e})\n\
           - `{cand_id}` vs `placebo_anchors`: p_strat_1={p_strat_plac:.3e} (2s={p_strat2_plac:.3e}), p_mc_1={p_mc_plac:.3e} (2s={p_mc2_plac:.3e})\n\
           - `{cand_id}` vs `text_zeroshot_32tok`: p_strat_1={p_strat_tz:.3e} (2s={p_strat2_tz:.3e}), p_mc_1={p_mc_tz:.3e} (2s={p_mc2_tz:.3e})\n\
           - `{cand_id}` vs `text_fewshot_structured_32tok`: net={net_tf:+}, p_strat_1={p_strat_tf:.3e} (2s={p_strat2_tf:.3e}), p_mc_1={p_mc_tf:.3e} (2s={p_mc2_tf:.3e})\n\
           - `{arm_latent_b_id}` vs `{arm_latent_a_id}`: net={net_latb_lata:+}, p_strat_1={p_strat_latb_lata:.3e} (2s={p_strat2_latb_lata:.3e}), p_mc_1={p_mc_latb_lata:.3e} (2s={p_mc2_latb_lata:.3e})\n\
         {unpinned_p_line}\
           - `{arm_cf_a_id}` vs `placebo`: p_strat_1={p_strat_cfa:.3e} | `{arm_cf_b_id}` vs `placebo`: p_strat_1={p_strat_cfb:.3e}\n",
        manifest.lockbox_id,
        submission.attempt_id,
        submission.model_label,
        submission.device_name,
        submission.selected_cf_source_arm,
        solo_stats.0,
        solo_stats.1,
        plac_stats.0,
        plac_stats.1,
        tzero_stats.0,
        tzero_stats.1,
        tzero_stats.4,
        tfew_stats.0,
        tfew_stats.1,
        tfew_stats.4,
        lata_stats.0,
        lata_stats.1,
        lata_stats.4,
        latb_stats.0,
        latb_stats.1,
        latb_stats.4,
        cfa_stats.2,
        cfa_stats.0,
        cfb_stats.3,
        cfb_stats.0,
    );

    Ok(GradedLatentMultiHopBundle {
        aggregate_verdict_json,
        receipt_json,
        updated_ledger,
        summary_markdown,
    })
}

// ---------------------------------------------------------------------------
// JSON Field Helpers
// ---------------------------------------------------------------------------

fn req_i64_4(v: &JsonValue, key: &str) -> Result<[i64; 4], String> {
    let arr = v
        .req_field(key)?
        .as_array()
        .ok_or_else(|| format!("field `{key}` must be array"))?;
    if arr.len() != 4 {
        return Err(format!("field `{key}` must have 4 elements"));
    }
    Ok([
        arr[0].as_i64().ok_or("array elem 0 must be int")?,
        arr[1].as_i64().ok_or("array elem 1 must be int")?,
        arr[2].as_i64().ok_or("array elem 2 must be int")?,
        arr[3].as_i64().ok_or("array elem 3 must be int")?,
    ])
}

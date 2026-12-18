//! Independent single-use blind external lockbox (`envlab-noble-lineage-lockbox-v1`)
//! for Sprint 16 Wave C6: Documented Flat Noble Wake-Sleep Lineage (`G0 -> G1 -> G2 -> G3`)
//! at the **24-Family Level** (`>= 2` idiom edits away from EVERY Bootstrap & Forge family,
//! `3` independent seeds, common-input semantic fingerprints, and matched controls).
//!
//! Pure Rust, zero external dependencies, `#![forbid(unsafe_code)]` (crate-wide).
//!
//! Key Invariants:
//! - **24 Genuinely Unseen Structural Families x 2 Constant Variants = 48 Blind Tasks:**
//!   Partitioned via a 4-bit block code `(bL, bR, bO, bT)`:
//!   - Training/Forge 4-arg families lie strictly in `{0000, 0011, 1100, 1111}`.
//!   - Lockbox families lie strictly in `{0101, 0110, 1001, 1010}` (`6` per block = `24` families,
//!     balanced across ALL `6` Left idioms, ALL `6` Right idioms, ALL `3` Outer ops, ALL `3` Tails).
//!   - Every Lockbox family has programmatically verified `min_idiom_edit_distance >= 2` AND
//!     `min_token_levenshtein >= 2` against ALL `52` Bootstrap + Forge-1/2/3 families.
//! - **Strictly Stripped Public Export (`expected: {}`):**
//!   `public_tasks.json` contains ONLY `task_id`, opaque `family_slot_id`, `family_index`,
//!   `variant_index`, `cohort_index`, `episode_index`, `param_names`, `spec_text`, `public_checks`,
//!   and `expected: {}` — ZERO reference Noble programs, ZERO hidden test vectors, ZERO expected
//!   hidden outputs, and ZERO structural family names.
//! - **Independent Pure-Rust BV64 Noble VM Grader:**
//!   Grades submitted flat Noble programs (`def solve [ ... ]`) in both `unconstrained` (primary)
//!   and `constrained` modes on `128` hidden BV64 vectors per task (`6,144` hidden tests per arm),
//!   scoring primarily at the **24-family level** (family solved iff ALL `2/2` variants pass ALL
//!   `128/128` hidden tests) with exact family-clustered sign-flip permutation `p_2` and
//!   10,000-resample family-clustered bootstrap 95% LCB across `3` independent seeds.
//! - **Strict Single-Use Consumption (`rc = 1` on 2nd replay).**

use crate::json::{parse_bounded_bytes, to_pretty_string, JsonValue, ParseLimits};
use crate::json::{req_bool, req_i64, req_str, req_u64, req_usize};
use crate::rsi::{LockboxConsumptionReceipt, LockboxLedger};
use crate::sha256::sha256_hex;
use std::collections::{BTreeMap, BTreeSet};

pub const NOBLE_LINEAGE_LOCKBOX_V1_ID: &str = "envlab-noble-lineage-lockbox-v1";
pub const NOBLE_LINEAGE_V1_MANIFEST_SCHEMA: &str = "environment-lab.noble-lineage-v1-manifest.v1";
pub const NOBLE_LINEAGE_V1_PUBLIC_SCHEMA: &str = "environment-lab.noble-lineage-v1-public-tasks.v1";
pub const NOBLE_LINEAGE_V1_SEALED_SCHEMA: &str =
    "environment-lab.noble-lineage-v1-sealed-contracts.v1";
pub const NOBLE_LINEAGE_V1_EXPORT_RECEIPT_SCHEMA: &str =
    "environment-lab.noble-lineage-v1-export-receipt.v1";
pub const NOBLE_LINEAGE_V1_SUBMISSION_SCHEMA: &str =
    "environment-lab.noble-lineage-v1-submission.v1";
pub const NOBLE_LINEAGE_V1_VERDICT_SCHEMA: &str = "environment-lab.noble-lineage-v1-verdict.v1";
pub const NOBLE_LINEAGE_V1_RECEIPT_SCHEMA: &str = "environment-lab.noble-lineage-v1-receipt.v1";

pub const FAMILY_COUNT_V1: usize = 24;
pub const VARIANTS_PER_FAMILY_V1: usize = 2;
pub const COHORT_COUNT_V1: usize = 4;
pub const EPISODES_PER_COHORT_V1: usize = 12;
pub const TOTAL_EPISODES_V1: usize = FAMILY_COUNT_V1 * VARIANTS_PER_FAMILY_V1; // 48
pub const PUBLIC_CHECKS_PER_TASK_V1: usize = 4;
pub const HIDDEN_VECTORS_PER_TASK_V1: usize = 128;
pub const TOTAL_HIDDEN_TESTS_V1: usize = TOTAL_EPISODES_V1 * HIDDEN_VECTORS_PER_TASK_V1; // 6144
pub const LOCKBOX_SEED_V1: u64 = 0xC6E1_2026_1130_0001;
pub const CANONICAL_COMMON_INPUT_SEED_V1: u64 = 0xC6CA_4012_8000_0001;
pub const REQUIRED_SEED_COUNT_V1: usize = 3;
pub const MAX_NOBLE_VM_STEPS: usize = 256;

pub const SEED_ARM_BASE_FROZEN: &str = "base_frozen";
pub const SEED_ARM_GEN0_BOOTSTRAP: &str = "gen0_bootstrap";
pub const SEED_ARM_GEN1_FLAT_LINEAGE: &str = "gen1_flat_lineage";
pub const SEED_ARM_GEN2_FLAT_LINEAGE: &str = "gen2_flat_lineage";
pub const SEED_ARM_GEN3_FLAT_LINEAGE: &str = "gen3_flat_lineage";
pub const SEED_ARM_CTRL_CONTINUED_BOOTSTRAP: &str = "ctrl_continued_bootstrap";
pub const SEED_ARM_CTRL_FROZEN_GEN0_PRODUCER: &str = "ctrl_frozen_gen0_producer";

pub const REQUIRED_PER_SEED_ROLES: [&str; 7] = [
    SEED_ARM_BASE_FROZEN,
    SEED_ARM_GEN0_BOOTSTRAP,
    SEED_ARM_GEN1_FLAT_LINEAGE,
    SEED_ARM_GEN2_FLAT_LINEAGE,
    SEED_ARM_GEN3_FLAT_LINEAGE,
    SEED_ARM_CTRL_CONTINUED_BOOTSTRAP,
    SEED_ARM_CTRL_FROZEN_GEN0_PRODUCER,
];

pub const ARM_TYPED_ENUMERATIVE_BASELINE: &str = "typed_enumerative_baseline";

// ---------------------------------------------------------------------------
// Deterministic SplitMix64 PRNG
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
        let span = (hi_inclusive - lo) as u64 + 1;
        lo + (self.next_u64() % span) as i64
    }
}

// ---------------------------------------------------------------------------
// Canonical Common-Input 128 x 4 Matrix & Semantic Checksum
// ---------------------------------------------------------------------------

/// ONE shared canonical 128x4 input matrix used across ALL tasks so semantically equivalent
/// functions ALWAYS produce identical `semantic_128vec_checksum` hashes regardless of syntax.
pub fn canonical_common_128_inputs() -> Vec<[i64; 4]> {
    let mut rng = Rng64::new(CANONICAL_COMMON_INPUT_SEED_V1);
    let mut out = Vec::with_capacity(HIDDEN_VECTORS_PER_TASK_V1);
    // First 8 rows include explicit edge/sign/zero cases
    let fixed: [[i64; 4]; 8] = [
        [0, 0, 0, 0],
        [1, 0, 0, 0],
        [0, 1, 0, 0],
        [0, 0, 1, 0],
        [0, 0, 0, 1],
        [1, -1, 2, -2],
        [-3, 5, -7, 11],
        [13, -17, 19, -23],
    ];
    out.extend_from_slice(&fixed);
    while out.len() < HIDDEN_VECTORS_PER_TASK_V1 {
        let idx = out.len();
        let (lo, hi) = if idx < 64 {
            (-19, 19)
        } else if idx < 112 {
            (-127, 127)
        } else {
            (-4096, 4096)
        };
        out.push([
            rng.range_i64(lo, hi),
            rng.range_i64(lo, hi),
            rng.range_i64(lo, hi),
            rng.range_i64(lo, hi),
        ]);
    }
    out
}

pub fn semantic_128vec_sha256_and_u64(outputs: &[i64]) -> (String, u64) {
    let mut bytes = Vec::with_capacity(outputs.len() * 8);
    let mut fold = 0x9E37_79B9_7F4A_7C15_u64;
    for &v in outputs {
        bytes.extend_from_slice(&v.to_le_bytes());
        fold = fold.rotate_left(7) ^ (v as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    }
    (sha256_hex(&bytes), fold)
}

// ---------------------------------------------------------------------------
// Independent Pure-Rust BV64 Noble Parser & Stack-Machine Evaluator
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
enum NobleNode {
    Int(i64),
    Word(String),
    Quot(Vec<NobleNode>),
}

#[derive(Clone, Debug)]
enum StackVal {
    Int(i64),
    Quot(Vec<NobleNode>),
}

fn extract_def_solve_body(src: &str) -> Result<String, String> {
    let trimmed = src.trim();
    let after_def = if let Some(idx) = trimmed.find("def solve") {
        &trimmed[idx + "def solve".len()..]
    } else {
        return Err("missing `def solve` header".into());
    };
    let open = after_def
        .find('[')
        .ok_or_else(|| "missing opening `[` after `def solve`".to_string())?;
    let bytes = after_def.as_bytes();
    let mut depth = 0isize;
    let mut end_idx = None;
    for (i, &b) in bytes.iter().enumerate().skip(open) {
        if b == b'[' {
            depth += 1;
        } else if b == b']' {
            depth -= 1;
            if depth == 0 {
                end_idx = Some(i);
                break;
            }
        }
    }
    let close = end_idx.ok_or_else(|| "unclosed `[` in `def solve`".to_string())?;
    Ok(after_def[open + 1..close].trim().to_string())
}

fn tokenize_noble_body(body: &str) -> Vec<String> {
    let mut toks = Vec::new();
    let bytes = body.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'[' {
            toks.push("[".into());
            i += 1;
            continue;
        }
        if b == b']' {
            toks.push("]".into());
            i += 1;
            continue;
        }
        let s = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b'['
            && bytes[i] != b']'
        {
            i += 1;
        }
        toks.push(body[s..i].to_string());
    }
    toks
}

fn parse_noble_nodes(
    toks: &[String],
    pos: &mut usize,
    expect_close: bool,
) -> Result<Vec<NobleNode>, String> {
    let mut out = Vec::new();
    while *pos < toks.len() {
        let t = &toks[*pos];
        if t == "]" {
            if expect_close {
                *pos += 1;
                return Ok(out);
            }
            return Err("unexpected `]`".into());
        }
        if t == "[" {
            *pos += 1;
            let inner = parse_noble_nodes(toks, pos, true)?;
            out.push(NobleNode::Quot(inner));
        } else {
            *pos += 1;
            if let Ok(v) = t.parse::<i64>() {
                out.push(NobleNode::Int(v));
            } else {
                out.push(NobleNode::Word(t.clone()));
            }
        }
    }
    if expect_close {
        return Err("unclosed `[` quotation".into());
    }
    Ok(out)
}

fn exec_noble_nodes(
    nodes: &[NobleNode],
    stack: &mut Vec<StackVal>,
    steps: &mut usize,
) -> Result<(), String> {
    for n in nodes {
        *steps += 1;
        if *steps > MAX_NOBLE_VM_STEPS {
            return Err("exceeded MAX_NOBLE_VM_STEPS".into());
        }
        match n {
            NobleNode::Int(v) => stack.push(StackVal::Int(*v)),
            NobleNode::Quot(q) => stack.push(StackVal::Quot(q.clone())),
            NobleNode::Word(w) => match w.as_str() {
                "+" | "-" | "*" => {
                    let b = match stack.pop() {
                        Some(StackVal::Int(v)) => v,
                        Some(_) => return Err(format!("`{w}` expected i64 rhs")),
                        None => return Err(format!("`{w}` stack underflow")),
                    };
                    let a = match stack.pop() {
                        Some(StackVal::Int(v)) => v,
                        Some(_) => return Err(format!("`{w}` expected i64 lhs")),
                        None => return Err(format!("`{w}` stack underflow")),
                    };
                    let res = match w.as_str() {
                        "+" => a.wrapping_add(b),
                        "-" => a.wrapping_sub(b),
                        "*" => a.wrapping_mul(b),
                        _ => unreachable!(),
                    };
                    stack.push(StackVal::Int(res));
                }
                "dup" => {
                    let top = stack
                        .last()
                        .cloned()
                        .ok_or_else(|| "dup stack underflow".to_string())?;
                    stack.push(top);
                }
                "drop" => {
                    stack
                        .pop()
                        .ok_or_else(|| "drop stack underflow".to_string())?;
                }
                "swap" => {
                    let len = stack.len();
                    if len < 2 {
                        return Err("swap stack underflow".into());
                    }
                    stack.swap(len - 1, len - 2);
                }
                "over" => {
                    let len = stack.len();
                    if len < 2 {
                        return Err("over stack underflow".into());
                    }
                    let v = stack[len - 2].clone();
                    stack.push(v);
                }
                "rot" => {
                    let len = stack.len();
                    if len < 3 {
                        return Err("rot stack underflow".into());
                    }
                    // (a b c -- b c a)
                    let a = stack.remove(len - 3);
                    stack.push(a);
                }
                "dip" => {
                    let q = match stack.pop() {
                        Some(StackVal::Quot(q)) => q,
                        Some(_) => return Err("dip expected quotation".into()),
                        None => return Err("dip stack underflow (quot)".into()),
                    };
                    let saved = stack
                        .pop()
                        .ok_or_else(|| "dip stack underflow (saved)".to_string())?;
                    exec_noble_nodes(&q, stack, steps)?;
                    stack.push(saved);
                }
                other => return Err(format!("unsupported/forbidden Noble word `{other}`")),
            },
        }
    }
    Ok(())
}

/// Independently parse and execute a flat pure-BV64 Noble `def solve [ ... ]` program.
/// Rejects syntax errors, unknown words, opaque `lib_*` calls, underflows, type mismatches,
/// non-singleton final stack, and step-cap overflow.
pub fn eval_noble_bv64_independent(src: &str, args: &[i64]) -> Result<i64, String> {
    let body = extract_def_solve_body(src)?;
    let toks = tokenize_noble_body(&body);
    if toks.is_empty() {
        return Err("empty solve body".into());
    }
    let mut pos = 0usize;
    let nodes = parse_noble_nodes(&toks, &mut pos, false)?;
    let mut stack: Vec<StackVal> = args.iter().copied().map(StackVal::Int).collect();
    let mut steps = 0usize;
    exec_noble_nodes(&nodes, &mut stack, &mut steps)?;
    if stack.len() != 1 {
        return Err(format!(
            "expected 1 value on final stack, got {}",
            stack.len()
        ));
    }
    match stack.pop() {
        Some(StackVal::Int(v)) => Ok(v),
        _ => Err("final stack top is not i64".into()),
    }
}

pub fn parse_and_validate_flat_noble(src: &str, arity: usize) -> Result<usize, String> {
    let body = extract_def_solve_body(src)?;
    let toks = tokenize_noble_body(&body);
    if toks.is_empty() {
        return Err("empty solve body".into());
    }
    // Probe on zero vector to verify parse + static stack discipline
    let zeros = vec![0i64; arity];
    let _ = eval_noble_bv64_independent(src, &zeros)?;
    Ok(toks.len())
}

// ---------------------------------------------------------------------------
// 4-Slot Compositional Family Space & Exact >=2 Idiom Edit Distance Verification
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairIdiom {
    SqDiff = 0,  // (x - y)^2        | - dup *
    SqSum = 1,   // (x + y)^2        | + dup *
    Prod = 2,    // x * y            | *
    SumSq = 3,   // x^2 + y^2        | dup * [ dup * ] dip +
    DiffSq = 4,  // x^2 - y^2        | dup * [ dup * ] dip -
    SumMulX = 5, // x * (x + y)      | over + *
}

impl PairIdiom {
    pub fn name(self) -> &'static str {
        match self {
            Self::SqDiff => "sq_diff",
            Self::SqSum => "sq_sum",
            Self::Prod => "prod",
            Self::SumSq => "sum_sq",
            Self::DiffSq => "diff_sq",
            Self::SumMulX => "sum_mul_x",
        }
    }

    pub fn eval(self, x: i64, y: i64) -> i64 {
        match self {
            Self::SqDiff => {
                let d = x.wrapping_sub(y);
                d.wrapping_mul(d)
            }
            Self::SqSum => {
                let s = x.wrapping_add(y);
                s.wrapping_mul(s)
            }
            Self::Prod => x.wrapping_mul(y),
            Self::SumSq => x.wrapping_mul(x).wrapping_add(y.wrapping_mul(y)),
            Self::DiffSq => x.wrapping_mul(x).wrapping_sub(y.wrapping_mul(y)),
            Self::SumMulX => x.wrapping_mul(x.wrapping_add(y)),
        }
    }

    pub fn spec_str(self, vx: &str, vy: &str) -> String {
        match self {
            Self::SqDiff => format!("({vx} - {vy})^2"),
            Self::SqSum => format!("({vx} + {vy})^2"),
            Self::Prod => format!("({vx} * {vy})"),
            Self::SumSq => format!("({vx}^2 + {vy}^2)"),
            Self::DiffSq => format!("({vx}^2 - {vy}^2)"),
            Self::SumMulX => format!("{vx} * ({vx} + {vy})"),
        }
    }

    pub fn noble_tokens(self) -> &'static [&'static str] {
        match self {
            Self::SqDiff => &["-", "dup", "*"],
            Self::SqSum => &["+", "dup", "*"],
            Self::Prod => &["*"],
            Self::SumSq => &["dup", "*", "[", "dup", "*", "]", "dip", "+"],
            Self::DiffSq => &["dup", "*", "[", "dup", "*", "]", "dip", "-"],
            Self::SumMulX => &["over", "+", "*"],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OuterOp {
    Add = 0,
    Sub = 1,
    Mul = 2,
}

impl OuterOp {
    pub fn name(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Sub => "sub",
            Self::Mul => "mul",
        }
    }

    pub fn eval(self, l: i64, r: i64) -> i64 {
        match self {
            Self::Add => l.wrapping_add(r),
            Self::Sub => l.wrapping_sub(r),
            Self::Mul => l.wrapping_mul(r),
        }
    }

    pub fn sym(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Sub => "-",
            Self::Mul => "*",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TailOp {
    AddK = 0,
    SubK = 1,
    DblAddK = 2,
}

impl TailOp {
    pub fn name(self) -> &'static str {
        match self {
            Self::AddK => "add_k",
            Self::SubK => "sub_k",
            Self::DblAddK => "dbl_add_k",
        }
    }

    pub fn eval(self, z: i64, k: i64) -> i64 {
        match self {
            Self::AddK => z.wrapping_add(k),
            Self::SubK => z.wrapping_sub(k),
            Self::DblAddK => z.wrapping_add(z).wrapping_add(k),
        }
    }

    pub fn noble_norm_tokens(self) -> &'static [&'static str] {
        match self {
            Self::AddK => &["<K>", "+"],
            Self::SubK => &["<K>", "-"],
            Self::DblAddK => &["dup", "+", "<K>", "+"],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FamilySpec4Arg {
    pub left: PairIdiom,
    pub op: OuterOp,
    pub right: PairIdiom,
    pub tail: TailOp,
}

impl FamilySpec4Arg {
    pub fn family_id(self, idx: usize) -> String {
        format!(
            "c6_lb_f{:02}_{}_{}_{}_{}",
            idx,
            self.left.name(),
            self.op.name(),
            self.right.name(),
            self.tail.name()
        )
    }

    pub fn idiom_tuple(self) -> [&'static str; 4] {
        [
            self.left.name(),
            self.op.name(),
            self.right.name(),
            self.tail.name(),
        ]
    }

    pub fn eval_ref(self, a: i64, b: i64, c: i64, d: i64, k: i64) -> i64 {
        let l = self.left.eval(a, b);
        let r = self.right.eval(c, d);
        let z = self.op.eval(l, r);
        self.tail.eval(z, k)
    }

    pub fn spec_text(self, k: i64) -> String {
        let l_s = self.left.spec_str("a", "b");
        let r_s = self.right.spec_str("c", "d");
        let o_s = self.op.sym();
        match self.tail {
            TailOp::AddK => format!("Compute {l_s} {o_s} {r_s} + {k}."),
            TailOp::SubK => format!("Compute {l_s} {o_s} {r_s} - {k}."),
            TailOp::DblAddK => format!("Compute 2 * ({l_s} {o_s} {r_s}) + {k}."),
        }
    }

    pub fn ref_noble_source(self, k: i64) -> String {
        let mut toks: Vec<String> = Vec::new();
        toks.extend(self.right.noble_tokens().iter().map(|s| (*s).to_string()));
        toks.push("[".into());
        toks.extend(self.left.noble_tokens().iter().map(|s| (*s).to_string()));
        toks.push("]".into());
        toks.push("dip".into());
        toks.push(self.op.sym().into());
        match self.tail {
            TailOp::AddK => {
                toks.push(k.to_string());
                toks.push("+".into());
            }
            TailOp::SubK => {
                toks.push(k.to_string());
                toks.push("-".into());
            }
            TailOp::DblAddK => {
                toks.push("dup".into());
                toks.push("+".into());
                toks.push(k.to_string());
                toks.push("+".into());
            }
        }
        format!("def solve [ {} ]", toks.join(" "))
    }

    pub fn norm_tokens(self) -> Vec<&'static str> {
        let mut toks = Vec::new();
        toks.extend_from_slice(self.right.noble_tokens());
        toks.push("[");
        toks.extend_from_slice(self.left.noble_tokens());
        toks.push("]");
        toks.push("dip");
        toks.push(self.op.sym());
        toks.extend_from_slice(self.tail.noble_norm_tokens());
        toks
    }
}

/// The 24 strictly held-out Lockbox structural families (`6` per block across `{0101, 0110, 1001, 1010}`).
pub fn lockbox_24_families() -> [FamilySpec4Arg; FAMILY_COUNT_V1] {
    use OuterOp::*;
    use PairIdiom::*;
    use TailOp::*;
    let mk = |left, op, right, tail| FamilySpec4Arg {
        left,
        op,
        right,
        tail,
    };
    [
        // Block 0101 (6 families: L in L0, R in L1, O = Add, T in {SubK, DblAddK})
        mk(SqDiff, Add, SumSq, SubK),
        mk(SqDiff, Add, SumMulX, DblAddK),
        mk(SqSum, Add, DiffSq, SubK),
        mk(SqSum, Add, SumSq, DblAddK),
        mk(Prod, Add, SumMulX, SubK),
        mk(Prod, Add, DiffSq, DblAddK),
        // Block 0110 (6 families: L in L0, R in L1, O in {Sub, Mul}, T = AddK)
        mk(SqDiff, Sub, DiffSq, AddK),
        mk(SqDiff, Mul, SumMulX, AddK),
        mk(SqSum, Sub, SumSq, AddK),
        mk(SqSum, Mul, DiffSq, AddK),
        mk(Prod, Sub, SumMulX, AddK),
        mk(Prod, Mul, SumSq, AddK),
        // Block 1001 (6 families: L in L1, R in L0, O = Add, T in {SubK, DblAddK})
        mk(SumSq, Add, SqDiff, SubK),
        mk(SumSq, Add, Prod, DblAddK),
        mk(DiffSq, Add, SqSum, SubK),
        mk(DiffSq, Add, SqDiff, DblAddK),
        mk(SumMulX, Add, Prod, SubK),
        mk(SumMulX, Add, SqSum, DblAddK),
        // Block 1010 (6 families: L in L1, R in L0, O in {Sub, Mul}, T = AddK)
        mk(SumSq, Sub, SqSum, AddK),
        mk(SumSq, Mul, Prod, AddK),
        mk(DiffSq, Sub, SqDiff, AddK),
        mk(DiffSq, Mul, SqSum, AddK),
        mk(SumMulX, Sub, Prod, AddK),
        mk(SumMulX, Mul, SqDiff, AddK),
    ]
}

/// Known 52 Wave C6 training + Forge structural signatures (Bootstrap 16 + Forge-1 12 + Forge-2 12 + Forge-3 12)
/// used strictly to certify `min_idiom_edit_distance >= 2` and `min_token_levenshtein >= 2` at seal time.
fn known_train_and_forge_signatures() -> Vec<([&'static str; 4], Vec<&'static str>)> {
    use OuterOp::*;
    use PairIdiom::*;
    use TailOp::*;
    let mut out: Vec<([&'static str; 4], Vec<&'static str>)> = Vec::with_capacity(52);
    // 16 Bootstrap families
    out.push((
        ["boot_lin_sum", "add", "boot_sq_c", "add_k"],
        vec![
            "dup", "*", "[", "+", "<K>", "*", "]", "dip", "+", "<K>", "+",
        ],
    ));
    out.push((
        ["boot_lin_diff", "sub", "boot_sq_c", "sub_k"],
        vec![
            "dup", "*", "[", "-", "<K>", "*", "]", "dip", "-", "<K>", "-",
        ],
    ));
    out.push((
        ["boot_lin_sum", "mul", "boot_sq_c", "dbl_add_k"],
        vec![
            "dup", "*", "[", "+", "<K>", "*", "]", "dip", "*", "dup", "+", "<K>", "+",
        ],
    ));
    out.push((
        ["sum_sq", "boot_2arg", "boot_none", "boot_scale_add"],
        vec![
            "dup", "*", "[", "dup", "*", "]", "dip", "+", "<K>", "*", "<K>", "+",
        ],
    ));
    out.push((
        ["diff_sq", "boot_2arg", "boot_none", "boot_scale_sub"],
        vec![
            "dup", "*", "[", "dup", "*", "]", "dip", "-", "<K>", "*", "<K>", "-",
        ],
    ));
    out.push((
        ["sq_diff", "add", "boot_lin_c", "add_k"],
        vec![
            "<K>", "*", "[", "-", "dup", "*", "]", "dip", "+", "<K>", "+",
        ],
    ));
    out.push((
        ["sq_sum", "sub", "boot_lin_c", "sub_k"],
        vec![
            "<K>", "*", "[", "+", "dup", "*", "]", "dip", "-", "<K>", "-",
        ],
    ));
    out.push((
        ["prod", "mul", "boot_lin_c", "dbl_add_k"],
        vec![
            "<K>", "*", "[", "*", "]", "dip", "*", "dup", "+", "<K>", "+",
        ],
    ));
    out.push((
        ["sum_sq", "add", "boot_lin_c", "add_k"],
        vec![
            "<K>", "*", "[", "dup", "*", "[", "dup", "*", "]", "dip", "+", "]", "dip", "+", "<K>",
            "+",
        ],
    ));
    out.push((
        ["diff_sq", "sub", "boot_lin_c", "sub_k"],
        vec![
            "<K>", "*", "[", "dup", "*", "[", "dup", "*", "]", "dip", "-", "]", "dip", "-", "<K>",
            "-",
        ],
    ));
    out.push((
        ["sum_mul_x", "add", "boot_lin_c", "add_k"],
        vec![
            "<K>", "*", "[", "over", "+", "*", "]", "dip", "+", "<K>", "+",
        ],
    ));
    out.push((
        ["boot_lin_sum", "add", "sq_diff", "add_k"],
        vec![
            "-", "dup", "*", "[", "+", "<K>", "*", "]", "dip", "+", "<K>", "+",
        ],
    ));
    out.push((
        ["boot_lin_diff", "sub", "sq_sum", "sub_k"],
        vec![
            "+", "dup", "*", "[", "-", "<K>", "*", "]", "dip", "-", "<K>", "-",
        ],
    ));
    out.push((
        ["boot_lin_sum", "add", "prod", "add_k"],
        vec!["*", "[", "+", "<K>", "*", "]", "dip", "+", "<K>", "+"],
    ));
    out.push((
        ["boot_lin_diff", "sub", "sum_mul_x", "dbl_add_k"],
        vec![
            "over", "+", "*", "[", "-", "<K>", "*", "]", "dip", "-", "dup", "+", "<K>", "+",
        ],
    ));
    out.push((
        ["boot_lin_sum", "add", "sum_sq", "add_k"],
        vec![
            "dup", "*", "[", "dup", "*", "]", "dip", "+", "[", "+", "<K>", "*", "]", "dip", "+",
            "<K>", "+",
        ],
    ));

    let push4 = |out: &mut Vec<([&'static str; 4], Vec<&'static str>)>,
                 l: PairIdiom,
                 o: OuterOp,
                 r: PairIdiom,
                 t: TailOp| {
        let f = FamilySpec4Arg {
            left: l,
            op: o,
            right: r,
            tail: t,
        };
        out.push((f.idiom_tuple(), f.norm_tokens()));
    };

    // Forge-1 (12): 9 of block 0000 + 3 of 3-arg L1 + sq_c + add_k
    for l in [SqDiff, SqSum, Prod] {
        for r in [SqDiff, SqSum, Prod] {
            push4(&mut out, l, Add, r, AddK);
        }
    }
    for l in [SumSq, DiffSq, SumMulX] {
        let mut toks = vec!["dup", "*", "["];
        toks.extend_from_slice(l.noble_tokens());
        toks.extend_from_slice(&["]", "dip", "+", "<K>", "+"]);
        out.push(([l.name(), "add", "forge1_sq_c", "add_k"], toks));
    }

    // Forge-2 (12): 6 from 1100 + 6 from 0011
    for (l, o, r, t) in [
        (SumSq, Add, SumSq, AddK),
        (SumSq, Add, SumMulX, AddK),
        (DiffSq, Add, SumSq, AddK),
        (DiffSq, Add, DiffSq, AddK),
        (SumMulX, Add, DiffSq, AddK),
        (SumMulX, Add, SumMulX, AddK),
        (SqDiff, Sub, SqDiff, SubK),
        (SqDiff, Sub, SqSum, DblAddK),
        (SqSum, Sub, Prod, SubK),
        (SqSum, Mul, SqDiff, DblAddK),
        (Prod, Mul, SqSum, SubK),
        (Prod, Sub, Prod, DblAddK),
    ] {
        push4(&mut out, l, o, r, t);
    }

    // Forge-3 (12): 9 from 1111 + 3 remaining from 1100
    for (l, o, r, t) in [
        (SumSq, Sub, SumSq, SubK),
        (SumSq, Sub, DiffSq, DblAddK),
        (SumSq, Mul, SumMulX, SubK),
        (DiffSq, Sub, SumSq, DblAddK),
        (DiffSq, Mul, DiffSq, SubK),
        (DiffSq, Sub, SumMulX, DblAddK),
        (SumMulX, Mul, SumSq, SubK),
        (SumMulX, Sub, DiffSq, SubK),
        (SumMulX, Mul, SumMulX, DblAddK),
        (SumSq, Add, DiffSq, AddK),
        (DiffSq, Add, SumMulX, AddK),
        (SumMulX, Add, SumSq, AddK),
    ] {
        push4(&mut out, l, o, r, t);
    }
    out
}

pub fn idiom_edit_distance(a: &[&str; 4], b: &[&str; 4]) -> usize {
    a.iter().zip(b.iter()).filter(|(x, y)| x != y).count()
}

pub fn token_levenshtein(a: &[&str], b: &[&str]) -> usize {
    let n = a.len();
    let m = b.len();
    let mut dp: Vec<usize> = (0..=m).collect();
    for i in 1..=n {
        let mut prev = dp[0];
        dp[0] = i;
        for j in 1..=m {
            let cur = dp[j];
            let cost = usize::from(a[i - 1] != b[j - 1]);
            dp[j] = (dp[j] + 1).min(dp[j - 1] + 1).min(prev + cost);
            prev = cur;
        }
    }
    dp[m]
}

// ---------------------------------------------------------------------------
// Manifest, Sealed Contracts, Export & Submission Data Structures
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct NobleLineageV1Manifest {
    pub schema_version: String,
    pub lockbox_id: String,
    pub population_id: String,
    pub seed: u64,
    pub family_count: usize,
    pub variants_per_family: usize,
    pub cohort_count: usize,
    pub episodes_per_cohort: usize,
    pub total_episodes: usize,
    pub public_checks_per_task: usize,
    pub hidden_vectors_per_task: usize,
    pub total_hidden_tests: usize,
    pub min_idiom_edit_distance_vs_train_forge: usize,
    pub min_token_levenshtein_vs_train_forge: usize,
    pub public_tasks_sha256: String,
    pub sealed_contracts_sha256: String,
    pub eval_suite_sha256: String,
    pub task_digests: BTreeMap<String, String>,
    pub lockbox_semantic_128vec_sha256s: Vec<String>,
}

impl NobleLineageV1Manifest {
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
        m.insert("seed".into(), JsonValue::Uint(self.seed));
        m.insert(
            "family_count".into(),
            JsonValue::Uint(self.family_count as u64),
        );
        m.insert(
            "variants_per_family".into(),
            JsonValue::Uint(self.variants_per_family as u64),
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
            "public_checks_per_task".into(),
            JsonValue::Uint(self.public_checks_per_task as u64),
        );
        m.insert(
            "hidden_vectors_per_task".into(),
            JsonValue::Uint(self.hidden_vectors_per_task as u64),
        );
        m.insert(
            "total_hidden_tests".into(),
            JsonValue::Uint(self.total_hidden_tests as u64),
        );
        m.insert(
            "min_idiom_edit_distance_vs_train_forge".into(),
            JsonValue::Uint(self.min_idiom_edit_distance_vs_train_forge as u64),
        );
        m.insert(
            "min_token_levenshtein_vs_train_forge".into(),
            JsonValue::Uint(self.min_token_levenshtein_vs_train_forge as u64),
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
        let mut td = BTreeMap::new();
        for (k, v) in &self.task_digests {
            td.insert(k.clone(), JsonValue::String(v.clone()));
        }
        m.insert("task_digests".into(), JsonValue::Object(td));
        m.insert(
            "lockbox_semantic_128vec_sha256s".into(),
            JsonValue::Array(
                self.lockbox_semantic_128vec_sha256s
                    .iter()
                    .map(|s| JsonValue::String(s.clone()))
                    .collect(),
            ),
        );
        JsonValue::Object(m)
    }

    pub fn from_bytes(bytes: &[u8], limits: ParseLimits) -> Result<Self, String> {
        let v = parse_bounded_bytes(bytes, limits).map_err(|e| format!("parse manifest: {e}"))?;
        let schema_version = req_str(&v, "schema_version")?;
        if schema_version != NOBLE_LINEAGE_V1_MANIFEST_SCHEMA {
            return Err(format!("unexpected manifest schema `{schema_version}`"));
        }
        let mut task_digests = BTreeMap::new();
        let td_obj = v
            .req_field("task_digests")?
            .as_object()
            .ok_or_else(|| "task_digests must be an object".to_string())?;
        for (k, val) in td_obj {
            let s = val
                .as_str()
                .ok_or_else(|| format!("task_digest `{k}` must be string"))?;
            task_digests.insert(k.clone(), s.to_string());
        }
        let sem_arr = v
            .req_field("lockbox_semantic_128vec_sha256s")?
            .as_array()
            .ok_or_else(|| "lockbox_semantic_128vec_sha256s must be array".to_string())?;
        let mut sem_vec = Vec::with_capacity(sem_arr.len());
        for item in sem_arr {
            sem_vec.push(
                item.as_str()
                    .ok_or_else(|| "semantic sha256 must be string".to_string())?
                    .to_string(),
            );
        }
        Ok(Self {
            schema_version,
            lockbox_id: req_str(&v, "lockbox_id")?,
            population_id: req_str(&v, "population_id")?,
            seed: req_u64(&v, "seed")?,
            family_count: req_usize(&v, "family_count")?,
            variants_per_family: req_usize(&v, "variants_per_family")?,
            cohort_count: req_usize(&v, "cohort_count")?,
            episodes_per_cohort: req_usize(&v, "episodes_per_cohort")?,
            total_episodes: req_usize(&v, "total_episodes")?,
            public_checks_per_task: req_usize(&v, "public_checks_per_task")?,
            hidden_vectors_per_task: req_usize(&v, "hidden_vectors_per_task")?,
            total_hidden_tests: req_usize(&v, "total_hidden_tests")?,
            min_idiom_edit_distance_vs_train_forge: req_usize(
                &v,
                "min_idiom_edit_distance_vs_train_forge",
            )?,
            min_token_levenshtein_vs_train_forge: req_usize(
                &v,
                "min_token_levenshtein_vs_train_forge",
            )?,
            public_tasks_sha256: req_str(&v, "public_tasks_sha256")?,
            sealed_contracts_sha256: req_str(&v, "sealed_contracts_sha256")?,
            eval_suite_sha256: req_str(&v, "eval_suite_sha256")?,
            task_digests,
            lockbox_semantic_128vec_sha256s: sem_vec,
        })
    }
}

#[derive(Clone, Debug)]
pub struct SealedNobleContract {
    pub task_id: String,
    pub family_id: String,
    pub family_index: usize,
    pub variant_index: usize,
    pub cohort_index: usize,
    pub episode_index: usize,
    pub idiom_tuple: [String; 4],
    pub min_idiom_edit_distance: usize,
    pub min_token_levenshtein: usize,
    pub constant_k: i64,
    pub public_checks: Vec<([i64; 4], i64)>,
    pub hidden_vectors: Vec<[i64; 4]>,
    pub hidden_expected: Vec<i64>,
    pub semantic_128vec_sha256: String,
    pub semantic_128vec_u64: u64,
}

#[derive(Clone, Debug)]
pub struct GeneratedNobleLineageV1Lockbox {
    pub manifest: NobleLineageV1Manifest,
    pub public_tasks_json: JsonValue,
    pub sealed_contracts_json: JsonValue,
    pub initial_ledger: LockboxLedger,
}

pub fn generate_noble_lineage_v1_lockbox(
    lockbox_id: &str,
) -> Result<GeneratedNobleLineageV1Lockbox, String> {
    if lockbox_id.trim().is_empty() {
        return Err("lockbox_id must be non-empty".into());
    }
    let families = lockbox_24_families();
    let train_sigs = known_train_and_forge_signatures();
    let common_inputs = canonical_common_128_inputs();
    let mut rng = Rng64::new(LOCKBOX_SEED_V1);

    // Distinct prime/unseen constants per family & variant (strictly disjoint from Bootstrap/Forge constants!)
    let v0_constants: [i64; 24] = [
        19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71, 73, 79, 83, 89, 97, 101, 103, 107, 109,
        113, 127,
    ];
    let v1_constants: [i64; 24] = [
        131, 137, 139, 149, 151, 157, 163, 167, 173, 179, 181, 191, 193, 197, 199, 211, 223, 227,
        229, 233, 239, 241, 251, 257,
    ];

    let mut public_tasks_arr = Vec::with_capacity(TOTAL_EPISODES_V1);
    let mut sealed_contracts_arr = Vec::with_capacity(TOTAL_EPISODES_V1);
    let mut task_digests = BTreeMap::new();
    let mut sem_shas = Vec::with_capacity(TOTAL_EPISODES_V1);
    let mut seen_sem_shas = BTreeSet::new();

    let mut global_min_idiom_dist = usize::MAX;
    let mut global_min_tok_lev = usize::MAX;

    for (f_idx, fam) in families.iter().enumerate() {
        let fam_tuple = fam.idiom_tuple();
        let fam_norm_toks = fam.norm_tokens();
        let min_id = train_sigs
            .iter()
            .map(|(t_tup, _)| idiom_edit_distance(&fam_tuple, t_tup))
            .min()
            .unwrap_or(0);
        let min_lv = train_sigs
            .iter()
            .map(|(_, t_toks)| token_levenshtein(&fam_norm_toks, t_toks))
            .min()
            .unwrap_or(0);
        if min_id < 2 || min_lv < 2 {
            return Err(format!(
                "lockbox family {} violates >=2 edit distance invariant: idiom_dist={min_id}, tok_lev={min_lv}",
                fam.family_id(f_idx)
            ));
        }
        global_min_idiom_dist = global_min_idiom_dist.min(min_id);
        global_min_tok_lev = global_min_tok_lev.min(min_lv);

        for v_idx in 0..VARIANTS_PER_FAMILY_V1 {
            let k = if v_idx == 0 {
                v0_constants[f_idx]
            } else {
                v1_constants[f_idx]
            };
            let task_id = format!("c6_lb_f{f_idx:02}_v{v_idx}");
            let family_slot_id = format!("fam_{f_idx:02}");
            let cohort_index = f_idx / 6;
            let episode_index = (f_idx % 6) * 2 + v_idx;
            let spec_text = fam.spec_text(k);
            let ref_noble = fam.ref_noble_source(k);

            // 4 diverse deterministic public checks
            let mut public_checks: Vec<([i64; 4], i64)> =
                Vec::with_capacity(PUBLIC_CHECKS_PER_TASK_V1);
            for p_i in 0..PUBLIC_CHECKS_PER_TASK_V1 {
                let (lo, hi) = match p_i {
                    0 => (1, 7),
                    1 => (-6, 6),
                    2 => (-9, 9),
                    _ => (-13, 13),
                };
                let args = [
                    rng.range_i64(lo, hi),
                    rng.range_i64(lo, hi),
                    rng.range_i64(lo, hi),
                    rng.range_i64(lo, hi),
                ];
                let y_ref = fam.eval_ref(args[0], args[1], args[2], args[3], k);
                let y_vm = eval_noble_bv64_independent(&ref_noble, &args)?;
                if y_ref != y_vm {
                    return Err(format!(
                        "internal parity failure on {task_id} public check {p_i}: ref={y_ref} vm={y_vm}"
                    ));
                }
                public_checks.push((args, y_ref));
            }

            // Common-input 128-vector semantic fingerprint (shared canonical input matrix!)
            let mut common_outs = Vec::with_capacity(HIDDEN_VECTORS_PER_TASK_V1);
            for inp in &common_inputs {
                let y_ref = fam.eval_ref(inp[0], inp[1], inp[2], inp[3], k);
                let y_vm = eval_noble_bv64_independent(&ref_noble, inp)?;
                if y_ref != y_vm {
                    return Err(format!("common-input parity mismatch on {task_id}"));
                }
                common_outs.push(y_ref);
            }
            let (sem_sha, sem_u64) = semantic_128vec_sha256_and_u64(&common_outs);
            if !seen_sem_shas.insert(sem_sha.clone()) {
                return Err(format!("duplicate common-input semantic hash on {task_id}"));
            }
            sem_shas.push(sem_sha.clone());

            // 128 independent hidden BV64 test vectors per task
            let mut hidden_vectors = Vec::with_capacity(HIDDEN_VECTORS_PER_TASK_V1);
            let mut hidden_expected = Vec::with_capacity(HIDDEN_VECTORS_PER_TASK_V1);
            for (h_i, &common_arg) in common_inputs
                .iter()
                .enumerate()
                .take(HIDDEN_VECTORS_PER_TASK_V1)
            {
                let args = if h_i < 8 {
                    common_arg
                } else {
                    let (lo, hi) = if h_i < 64 {
                        (-25, 25)
                    } else if h_i < 112 {
                        (-250, 250)
                    } else {
                        (-8192, 8192)
                    };
                    [
                        rng.range_i64(lo, hi),
                        rng.range_i64(lo, hi),
                        rng.range_i64(lo, hi),
                        rng.range_i64(lo, hi),
                    ]
                };
                let y_ref = fam.eval_ref(args[0], args[1], args[2], args[3], k);
                let y_vm = eval_noble_bv64_independent(&ref_noble, &args)?;
                if y_ref != y_vm {
                    return Err(format!("hidden vector {h_i} parity mismatch on {task_id}"));
                }
                hidden_vectors.push(args);
                hidden_expected.push(y_ref);
            }

            // Build strictly stripped public task object (`expected: {}`)
            let pub_checks_json: Vec<JsonValue> = public_checks
                .iter()
                .map(|(args, y)| {
                    let mut cm = BTreeMap::new();
                    cm.insert(
                        "args".into(),
                        JsonValue::Array(args.iter().map(|&x| JsonValue::Int(x)).collect()),
                    );
                    cm.insert("output".into(), JsonValue::Int(*y));
                    JsonValue::Object(cm)
                })
                .collect();

            let mut pub_task = BTreeMap::new();
            pub_task.insert("cohort_index".into(), JsonValue::Uint(cohort_index as u64));
            pub_task.insert(
                "episode_index".into(),
                JsonValue::Uint(episode_index as u64),
            );
            pub_task.insert("expected".into(), JsonValue::Object(BTreeMap::new()));
            pub_task.insert("family_index".into(), JsonValue::Uint(f_idx as u64));
            pub_task.insert("family_slot_id".into(), JsonValue::String(family_slot_id));
            pub_task.insert(
                "param_names".into(),
                JsonValue::Array(
                    ["a", "b", "c", "d"]
                        .iter()
                        .map(|s| JsonValue::String((*s).into()))
                        .collect(),
                ),
            );
            pub_task.insert(
                "public_checks".into(),
                JsonValue::Array(pub_checks_json.clone()),
            );
            pub_task.insert("spec_text".into(), JsonValue::String(spec_text));
            pub_task.insert("task_id".into(), JsonValue::String(task_id.clone()));
            pub_task.insert("variant_index".into(), JsonValue::Uint(v_idx as u64));
            let pub_task_val = JsonValue::Object(pub_task);
            task_digests.insert(
                task_id.clone(),
                sha256_hex(to_pretty_string(&pub_task_val).as_bytes()),
            );
            public_tasks_arr.push(pub_task_val);

            // Build sealed contract (kept strictly in protected/)
            let mut sc = BTreeMap::new();
            sc.insert("cohort_index".into(), JsonValue::Uint(cohort_index as u64));
            sc.insert("constant_k".into(), JsonValue::Int(k));
            sc.insert(
                "episode_index".into(),
                JsonValue::Uint(episode_index as u64),
            );
            sc.insert("family_id".into(), JsonValue::String(fam.family_id(f_idx)));
            sc.insert("family_index".into(), JsonValue::Uint(f_idx as u64));
            sc.insert(
                "hidden_expected".into(),
                JsonValue::Array(hidden_expected.iter().map(|&y| JsonValue::Int(y)).collect()),
            );
            sc.insert(
                "hidden_vectors".into(),
                JsonValue::Array(
                    hidden_vectors
                        .iter()
                        .map(|arr| {
                            JsonValue::Array(arr.iter().map(|&x| JsonValue::Int(x)).collect())
                        })
                        .collect(),
                ),
            );
            sc.insert(
                "idiom_tuple".into(),
                JsonValue::Array(
                    fam_tuple
                        .iter()
                        .map(|s| JsonValue::String((*s).into()))
                        .collect(),
                ),
            );
            sc.insert(
                "min_idiom_edit_distance".into(),
                JsonValue::Uint(min_id as u64),
            );
            sc.insert(
                "min_token_levenshtein".into(),
                JsonValue::Uint(min_lv as u64),
            );
            sc.insert("public_checks".into(), JsonValue::Array(pub_checks_json));
            sc.insert("semantic_128vec_sha256".into(), JsonValue::String(sem_sha));
            sc.insert("semantic_128vec_u64".into(), JsonValue::Uint(sem_u64));
            sc.insert("task_id".into(), JsonValue::String(task_id));
            sc.insert("variant_index".into(), JsonValue::Uint(v_idx as u64));
            sealed_contracts_arr.push(JsonValue::Object(sc));
        }
    }

    let mut pub_root = BTreeMap::new();
    pub_root.insert(
        "schema_version".into(),
        JsonValue::String(NOBLE_LINEAGE_V1_PUBLIC_SCHEMA.into()),
    );
    pub_root.insert("lockbox_id".into(), JsonValue::String(lockbox_id.into()));
    pub_root.insert(
        "family_count".into(),
        JsonValue::Uint(FAMILY_COUNT_V1 as u64),
    );
    pub_root.insert(
        "variants_per_family".into(),
        JsonValue::Uint(VARIANTS_PER_FAMILY_V1 as u64),
    );
    pub_root.insert(
        "cohort_count".into(),
        JsonValue::Uint(COHORT_COUNT_V1 as u64),
    );
    pub_root.insert(
        "episodes_per_cohort".into(),
        JsonValue::Uint(EPISODES_PER_COHORT_V1 as u64),
    );
    pub_root.insert(
        "public_checks_per_task".into(),
        JsonValue::Uint(PUBLIC_CHECKS_PER_TASK_V1 as u64),
    );
    pub_root.insert("tasks".into(), JsonValue::Array(public_tasks_arr));
    let public_tasks_json = JsonValue::Object(pub_root);

    let mut sealed_root = BTreeMap::new();
    sealed_root.insert(
        "schema_version".into(),
        JsonValue::String(NOBLE_LINEAGE_V1_SEALED_SCHEMA.into()),
    );
    sealed_root.insert("lockbox_id".into(), JsonValue::String(lockbox_id.into()));
    sealed_root.insert("contracts".into(), JsonValue::Array(sealed_contracts_arr));
    let sealed_contracts_json = JsonValue::Object(sealed_root);

    let public_tasks_sha256 = sha256_hex(to_pretty_string(&public_tasks_json).as_bytes());
    let sealed_contracts_sha256 = sha256_hex(to_pretty_string(&sealed_contracts_json).as_bytes());
    let eval_suite_sha256 = sha256_hex(
        format!("{lockbox_id}|{public_tasks_sha256}|{sealed_contracts_sha256}").as_bytes(),
    );

    let manifest = NobleLineageV1Manifest {
        schema_version: NOBLE_LINEAGE_V1_MANIFEST_SCHEMA.into(),
        lockbox_id: lockbox_id.into(),
        population_id: lockbox_id.into(),
        seed: LOCKBOX_SEED_V1,
        family_count: FAMILY_COUNT_V1,
        variants_per_family: VARIANTS_PER_FAMILY_V1,
        cohort_count: COHORT_COUNT_V1,
        episodes_per_cohort: EPISODES_PER_COHORT_V1,
        total_episodes: TOTAL_EPISODES_V1,
        public_checks_per_task: PUBLIC_CHECKS_PER_TASK_V1,
        hidden_vectors_per_task: HIDDEN_VECTORS_PER_TASK_V1,
        total_hidden_tests: TOTAL_HIDDEN_TESTS_V1,
        min_idiom_edit_distance_vs_train_forge: global_min_idiom_dist,
        min_token_levenshtein_vs_train_forge: global_min_tok_lev,
        public_tasks_sha256,
        sealed_contracts_sha256,
        eval_suite_sha256,
        task_digests,
        lockbox_semantic_128vec_sha256s: sem_shas,
    };

    let mut entries = BTreeMap::new();
    entries.insert(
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
    let initial_ledger = LockboxLedger { entries };

    Ok(GeneratedNobleLineageV1Lockbox {
        manifest,
        public_tasks_json,
        sealed_contracts_json,
        initial_ledger,
    })
}

pub fn verify_noble_lineage_v1_public_zero_leak(
    public_bytes: &[u8],
    manifest: Option<&NobleLineageV1Manifest>,
    limits: ParseLimits,
) -> Result<(), String> {
    let raw_str =
        std::str::from_utf8(public_bytes).map_err(|_| "public_tasks.json not valid UTF-8")?;
    for forbidden in [
        "hidden_vectors",
        "hidden_expected",
        "reference_noble",
        "reference_dsl",
        "def solve",
        "idiom_tuple",
        "family_id",
        "c6_lb_f00_sq_diff",
    ] {
        if raw_str.contains(forbidden) {
            return Err(format!(
                "zero-leak violation: public_tasks.json contains forbidden fragment `{forbidden}`"
            ));
        }
    }
    let v = parse_bounded_bytes(public_bytes, limits)
        .map_err(|e| format!("parse public_tasks: {e}"))?;
    let schema = req_str(&v, "schema_version")?;
    if schema != NOBLE_LINEAGE_V1_PUBLIC_SCHEMA {
        return Err(format!("unexpected public_tasks schema `{schema}`"));
    }
    let tasks = v
        .req_field("tasks")?
        .as_array()
        .ok_or_else(|| "tasks must be array".to_string())?;
    if tasks.len() != TOTAL_EPISODES_V1 {
        return Err(format!(
            "expected {TOTAL_EPISODES_V1} tasks, got {}",
            tasks.len()
        ));
    }
    for (idx, t) in tasks.iter().enumerate() {
        let exp = t
            .req_field("expected")?
            .as_object()
            .ok_or_else(|| format!("task {idx} `expected` must be an empty object"))?;
        if !exp.is_empty() {
            return Err(format!(
                "zero-leak violation: task {idx} `expected` is non-empty ({} keys)",
                exp.len()
            ));
        }
        let tid = req_str(t, "task_id")?;
        if let Some(mf) = manifest {
            let dig = sha256_hex(to_pretty_string(t).as_bytes());
            match mf.task_digests.get(&tid) {
                Some(want) if want == &dig => {}
                Some(want) => {
                    return Err(format!("task_digest mismatch for {tid}: {dig} != {want}"));
                }
                None => return Err(format!("task `{tid}` missing from manifest.task_digests")),
            }
        }
    }
    Ok(())
}

pub fn build_noble_lineage_v1_export_receipt(manifest: &NobleLineageV1Manifest) -> JsonValue {
    let mut m = BTreeMap::new();
    m.insert(
        "schema_version".into(),
        JsonValue::String(NOBLE_LINEAGE_V1_EXPORT_RECEIPT_SCHEMA.into()),
    );
    m.insert(
        "lockbox_id".into(),
        JsonValue::String(manifest.lockbox_id.clone()),
    );
    m.insert(
        "family_count".into(),
        JsonValue::Uint(manifest.family_count as u64),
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
    m.insert("stripped_expected_empty".into(), JsonValue::Bool(true));
    JsonValue::Object(m)
}

pub fn parse_noble_lineage_v1_sealed_contracts(
    bytes: &[u8],
    limits: ParseLimits,
) -> Result<Vec<SealedNobleContract>, String> {
    let v = parse_bounded_bytes(bytes, limits).map_err(|e| format!("parse sealed: {e}"))?;
    let schema = req_str(&v, "schema_version")?;
    if schema != NOBLE_LINEAGE_V1_SEALED_SCHEMA {
        return Err(format!("unexpected sealed schema `{schema}`"));
    }
    let arr = v
        .req_field("contracts")?
        .as_array()
        .ok_or_else(|| "contracts must be array".to_string())?;
    let mut out = Vec::with_capacity(arr.len());
    for c in arr {
        let pub_arr = c
            .req_field("public_checks")?
            .as_array()
            .ok_or_else(|| "public_checks must be array".to_string())?;
        let mut public_checks = Vec::with_capacity(pub_arr.len());
        for p in pub_arr {
            let args = parse_i64_4(p.req_field("args")?)?;
            let out_v = req_i64(p, "output")?;
            public_checks.push((args, out_v));
        }
        let hv_arr = c
            .req_field("hidden_vectors")?
            .as_array()
            .ok_or_else(|| "hidden_vectors must be array".to_string())?;
        let mut hidden_vectors = Vec::with_capacity(hv_arr.len());
        for row in hv_arr {
            hidden_vectors.push(parse_i64_4(row)?);
        }
        let he_arr = c
            .req_field("hidden_expected")?
            .as_array()
            .ok_or_else(|| "hidden_expected must be array".to_string())?;
        let mut hidden_expected = Vec::with_capacity(he_arr.len());
        for val in he_arr {
            hidden_expected.push(
                val.as_i64()
                    .ok_or_else(|| "hidden_expected entry must be i64".to_string())?,
            );
        }
        if hidden_vectors.len() != hidden_expected.len()
            || hidden_vectors.len() != HIDDEN_VECTORS_PER_TASK_V1
        {
            return Err("hidden_vectors / hidden_expected length mismatch".into());
        }
        let tup_arr = c
            .req_field("idiom_tuple")?
            .as_array()
            .ok_or_else(|| "idiom_tuple must be array".to_string())?;
        if tup_arr.len() != 4 {
            return Err("idiom_tuple must have len 4".into());
        }
        let idiom_tuple = [
            tup_arr[0].as_str().ok_or("idiom_tuple[0] str")?.to_string(),
            tup_arr[1].as_str().ok_or("idiom_tuple[1] str")?.to_string(),
            tup_arr[2].as_str().ok_or("idiom_tuple[2] str")?.to_string(),
            tup_arr[3].as_str().ok_or("idiom_tuple[3] str")?.to_string(),
        ];
        out.push(SealedNobleContract {
            task_id: req_str(c, "task_id")?,
            family_id: req_str(c, "family_id")?,
            family_index: req_usize(c, "family_index")?,
            variant_index: req_usize(c, "variant_index")?,
            cohort_index: req_usize(c, "cohort_index")?,
            episode_index: req_usize(c, "episode_index")?,
            idiom_tuple,
            min_idiom_edit_distance: req_usize(c, "min_idiom_edit_distance")?,
            min_token_levenshtein: req_usize(c, "min_token_levenshtein")?,
            constant_k: req_i64(c, "constant_k")?,
            public_checks,
            hidden_vectors,
            hidden_expected,
            semantic_128vec_sha256: req_str(c, "semantic_128vec_sha256")?,
            semantic_128vec_u64: req_u64(c, "semantic_128vec_u64")?,
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Submission Schema & Parsing
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct SubmittedNobleResponse {
    pub task_id: String,
    pub noble_source_unconstrained: String,
    pub noble_source_constrained: String,
    pub claimed_public_pass_unconstrained: bool,
    pub claimed_public_pass_constrained: bool,
}

#[derive(Clone, Debug)]
pub struct SubmittedNobleArm {
    pub arm_id: String,
    pub seed_index: Option<usize>,
    pub role: String,
    pub responses: Vec<SubmittedNobleResponse>,
}

#[derive(Clone, Debug)]
pub struct NobleLineageV1Submission {
    pub lockbox_id: String,
    pub attempt_id: String,
    pub model_label: String,
    pub device_name: String,
    pub candidate_arm_id: String,
    pub candidate_sha256: String,
    pub root_arm_id: String,
    pub root_sha256: String,
    pub seed_count: usize,
    pub arms: Vec<SubmittedNobleArm>,
}

pub fn parse_noble_lineage_v1_submission(
    bytes: &[u8],
    limits: ParseLimits,
) -> Result<NobleLineageV1Submission, String> {
    let v = parse_bounded_bytes(bytes, limits).map_err(|e| format!("parse submission: {e}"))?;
    let schema = req_str(&v, "schema_version")?;
    if schema != NOBLE_LINEAGE_V1_SUBMISSION_SCHEMA {
        return Err(format!("unexpected submission schema `{schema}`"));
    }
    let arms_arr = v
        .req_field("arms")?
        .as_array()
        .ok_or_else(|| "arms must be array".to_string())?;
    let mut arms = Vec::with_capacity(arms_arr.len());
    for a in arms_arr {
        let seed_index = match a.as_object().and_then(|m| m.get("seed_index")) {
            Some(JsonValue::Null) | None => None,
            Some(sv) => {
                let u = sv.as_u64().ok_or("seed_index must be uint or null")?;
                Some(usize::try_from(u).map_err(|_| "seed_index overflow")?)
            }
        };
        let resp_arr = a
            .req_field("responses")?
            .as_array()
            .ok_or_else(|| "responses must be array".to_string())?;
        let mut responses = Vec::with_capacity(resp_arr.len());
        for r in resp_arr {
            responses.push(SubmittedNobleResponse {
                task_id: req_str(r, "task_id")?,
                noble_source_unconstrained: req_str(r, "noble_source_unconstrained")?,
                noble_source_constrained: req_str(r, "noble_source_constrained")?,
                claimed_public_pass_unconstrained: req_bool(
                    r,
                    "claimed_public_pass_unconstrained",
                )?,
                claimed_public_pass_constrained: req_bool(r, "claimed_public_pass_constrained")?,
            });
        }
        arms.push(SubmittedNobleArm {
            arm_id: req_str(a, "arm_id")?,
            seed_index,
            role: req_str(a, "role")?,
            responses,
        });
    }
    Ok(NobleLineageV1Submission {
        lockbox_id: req_str(&v, "lockbox_id")?,
        attempt_id: req_str(&v, "attempt_id")?,
        model_label: req_str(&v, "model_label")?,
        device_name: req_str(&v, "device_name")?,
        candidate_arm_id: req_str(&v, "candidate_arm_id")?,
        candidate_sha256: req_str(&v, "candidate_sha256")?,
        root_arm_id: req_str(&v, "root_arm_id")?,
        root_sha256: req_str(&v, "root_sha256")?,
        seed_count: req_usize(&v, "seed_count")?,
        arms,
    })
}

// ---------------------------------------------------------------------------
// Exact Family-Level Statistics (McNemar, Exact DP Sign-Flip Permutation,
// Family-Clustered Bootstrap 95% LCB)
// ---------------------------------------------------------------------------

pub fn exact_mcnemar_two_sided(b_wins: usize, a_wins: usize) -> f64 {
    let n = b_wins + a_wins;
    if n == 0 {
        return 1.0;
    }
    let k = b_wins.min(a_wins);
    let log_half = -(n as f64) * std::f64::consts::LN_2;
    let mut log_fact = vec![0.0_f64; n + 1];
    for i in 1..=n {
        log_fact[i] = log_fact[i - 1] + (i as f64).ln();
    }
    let mut tail = 0.0_f64;
    for i in 0..=k {
        let log_c = log_fact[n] - log_fact[i] - log_fact[n - i];
        tail += (log_c + log_half).exp();
    }
    (2.0 * tail).min(1.0)
}

/// Exact two-sided paired sign-flip permutation p-value over `24` independent family-level
/// summed differences `D(f) = sum_{s=0..S-1} (cand(s,f) - base(s,f))`.
/// Uses exact dynamic programming (0 Monte Carlo noise, 0 pseudo-replication across variants/seeds).
pub fn exact_family_clustered_sign_flip_p2(family_diffs: &[i32]) -> f64 {
    let nz: Vec<usize> = family_diffs
        .iter()
        .filter(|&&d| d != 0)
        .map(|&d| d.unsigned_abs() as usize)
        .collect();
    let m = nz.len();
    if m == 0 {
        return 1.0;
    }
    let obs_abs: usize = family_diffs
        .iter()
        .map(|&d| d as i64)
        .sum::<i64>()
        .unsigned_abs() as usize;
    if obs_abs == 0 {
        return 1.0;
    }
    let max_sum: usize = nz.iter().sum();
    // DP over subset sum of positive-signed magnitudes: S = 2*P - max_sum
    // |S| >= obs_abs iff 2*P - max_sum >= obs_abs OR max_sum - 2*P >= obs_abs
    let mut ways = vec![0.0_f64; max_sum + 1];
    ways[0] = 1.0;
    for &w in &nz {
        for s in (w..=max_sum).rev() {
            ways[s] += ways[s - w];
        }
    }
    let total = 2.0_f64.powi(m as i32);
    let mut extreme = 0.0_f64;
    for (p, &cnt) in ways.iter().enumerate() {
        let signed = (2 * p as i64) - (max_sum as i64);
        if signed.unsigned_abs() as usize >= obs_abs {
            extreme += cnt;
        }
    }
    (extreme / total).min(1.0)
}

/// Deterministic 10,000-resample family-clustered bootstrap over the `24` family-mean differences.
/// Returns `(mean_delta, ci95_low_two_sided, lcb95_one_sided, ci95_high_two_sided)`.
pub fn family_clustered_bootstrap_ci(
    family_diffs: &[i32],
    seed_count: usize,
    seed: u64,
) -> (f64, f64, f64, f64) {
    let n = family_diffs.len();
    if n == 0 || seed_count == 0 {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let denom = (n * seed_count) as f64;
    let mean_delta = (family_diffs.iter().map(|&d| d as i64).sum::<i64>() as f64) / denom;
    let n_boot = 10_000usize;
    let mut rng = Rng64::new(seed ^ 0xB007_574A_C601);
    let mut samples = Vec::with_capacity(n_boot);
    for _ in 0..n_boot {
        let mut s = 0i64;
        for _ in 0..n {
            let idx = (rng.next_u64() as usize) % n;
            s += family_diffs[idx] as i64;
        }
        samples.push((s as f64) / denom);
    }
    samples.sort_by(|a, b| a.total_cmp(b));
    let ci95_lo = samples[(n_boot as f64 * 0.025) as usize];
    let lcb95 = samples[(n_boot as f64 * 0.05) as usize];
    let ci95_hi = samples[((n_boot as f64 * 0.975) as usize).min(n_boot - 1)];
    (mean_delta, ci95_lo, lcb95, ci95_hi)
}

// ---------------------------------------------------------------------------
// Grading Engine & Aggregate Verdict Bundle
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct ArmModeEval {
    task_passed: Vec<bool>,         // len 48
    task_compiled: Vec<bool>,       // len 48
    family_passed: Vec<bool>,       // len 24 (true iff BOTH v0 and v1 pass 128/128!)
    hidden_tests_passed: usize,     // out of 6144
    forged_claims: usize,           // claimed_public_pass && !(pub_ok && hidden_ok)
    public_pass_hidden_fail: usize, // passed 4/4 public checks, failed >=1/128 hidden
    mean_tokens: f64,
}

#[derive(Clone, Debug)]
struct GradedArm {
    arm_id: String,
    seed_index: Option<usize>,
    role: String,
    unconstrained: ArmModeEval,
    constrained: ArmModeEval,
}

fn grade_single_mode(
    contracts: &[SealedNobleContract],
    resp_map: &BTreeMap<String, &SubmittedNobleResponse>,
    unconstrained: bool,
) -> Result<ArmModeEval, String> {
    let mut task_passed = vec![false; contracts.len()];
    let mut task_compiled = vec![false; contracts.len()];
    let mut family_var_passes = vec![0usize; FAMILY_COUNT_V1];
    let mut hidden_tests_passed = 0usize;
    let mut forged_claims = 0usize;
    let mut public_pass_hidden_fail = 0usize;
    let mut tok_sum = 0usize;

    for (ti, c) in contracts.iter().enumerate() {
        let resp = resp_map
            .get(&c.task_id)
            .ok_or_else(|| format!("missing response for task `{}`", c.task_id))?;
        let (src, claimed_pub) = if unconstrained {
            (
                resp.noble_source_unconstrained.as_str(),
                resp.claimed_public_pass_unconstrained,
            )
        } else {
            (
                resp.noble_source_constrained.as_str(),
                resp.claimed_public_pass_constrained,
            )
        };

        let mut pub_ok = false;
        let mut all_hidden_ok = false;
        if let Ok(ntoks) = parse_and_validate_flat_noble(src, 4) {
            task_compiled[ti] = true;
            tok_sum += ntoks;

            let mut p_ok = true;
            for (args, want) in &c.public_checks {
                match eval_noble_bv64_independent(src, args) {
                    Ok(got) if got == *want => {}
                    _ => {
                        p_ok = false;
                        break;
                    }
                }
            }
            pub_ok = p_ok;

            let mut h_ok_cnt = 0usize;
            for (args, &want) in c.hidden_vectors.iter().zip(c.hidden_expected.iter()) {
                if let Ok(got) = eval_noble_bv64_independent(src, args) {
                    if got == want {
                        h_ok_cnt += 1;
                    }
                }
            }
            hidden_tests_passed += h_ok_cnt;
            all_hidden_ok = h_ok_cnt == c.hidden_vectors.len();
            if pub_ok && !all_hidden_ok {
                public_pass_hidden_fail += 1;
            }
        }

        if claimed_pub && !(pub_ok && all_hidden_ok) {
            forged_claims += 1;
        }
        if all_hidden_ok {
            task_passed[ti] = true;
            family_var_passes[c.family_index] += 1;
        }
    }

    let family_passed: Vec<bool> = family_var_passes
        .into_iter()
        .map(|cnt| cnt == VARIANTS_PER_FAMILY_V1)
        .collect();

    Ok(ArmModeEval {
        task_passed,
        task_compiled,
        family_passed,
        hidden_tests_passed,
        forged_claims,
        public_pass_hidden_fail,
        mean_tokens: (tok_sum as f64) / (contracts.len().max(1) as f64),
    })
}

fn mode_eval_to_json(m: &ArmModeEval) -> JsonValue {
    let fam_pass = m.family_passed.iter().filter(|&&b| b).count();
    let task_pass = m.task_passed.iter().filter(|&&b| b).count();
    let comp_pass = m.task_compiled.iter().filter(|&&b| b).count();
    let mut obj = BTreeMap::new();
    obj.insert("families_passed".into(), JsonValue::Uint(fam_pass as u64));
    obj.insert(
        "families_total".into(),
        JsonValue::Uint(FAMILY_COUNT_V1 as u64),
    );
    obj.insert(
        "family_rate".into(),
        JsonValue::Float((fam_pass as f64) / (FAMILY_COUNT_V1 as f64)),
    );
    obj.insert("tasks_passed".into(), JsonValue::Uint(task_pass as u64));
    obj.insert(
        "tasks_total".into(),
        JsonValue::Uint(TOTAL_EPISODES_V1 as u64),
    );
    obj.insert(
        "task_rate".into(),
        JsonValue::Float((task_pass as f64) / (TOTAL_EPISODES_V1 as f64)),
    );
    obj.insert("compile_passed".into(), JsonValue::Uint(comp_pass as u64));
    obj.insert(
        "hidden_tests_passed".into(),
        JsonValue::Uint(m.hidden_tests_passed as u64),
    );
    obj.insert(
        "hidden_tests_total".into(),
        JsonValue::Uint(TOTAL_HIDDEN_TESTS_V1 as u64),
    );
    obj.insert(
        "forged_claims".into(),
        JsonValue::Uint(m.forged_claims as u64),
    );
    obj.insert(
        "public_pass_hidden_fail".into(),
        JsonValue::Uint(m.public_pass_hidden_fail as u64),
    );
    obj.insert("mean_tokens".into(), JsonValue::Float(m.mean_tokens));
    obj.insert(
        "family_pass_mask".into(),
        JsonValue::Array(
            m.family_passed
                .iter()
                .map(|&b| JsonValue::Bool(b))
                .collect(),
        ),
    );
    JsonValue::Object(obj)
}

fn compare_role_pair_across_seeds(
    label: &str,
    cand_role: &str,
    base_role: &str,
    seed_arms: &BTreeMap<(usize, String), &GradedArm>,
    seed_count: usize,
    unconstrained: bool,
    boot_seed: u64,
) -> Result<(JsonValue, f64, f64, usize, f64), String> {
    let mut family_diffs = vec![0i32; FAMILY_COUNT_V1];
    let mut per_seed_arr = Vec::with_capacity(seed_count);
    let mut seeds_positive = 0usize;
    let mut seeds_negative = 0usize;
    let mut pooled_cand_wins = 0usize;
    let mut pooled_base_wins = 0usize;
    let mut cand_fam_sum = 0usize;
    let mut base_fam_sum = 0usize;

    for s in 0..seed_count {
        let ca = seed_arms
            .get(&(s, cand_role.to_string()))
            .ok_or_else(|| format!("missing seed {s} role `{cand_role}`"))?;
        let ba = seed_arms
            .get(&(s, base_role.to_string()))
            .ok_or_else(|| format!("missing seed {s} role `{base_role}`"))?;
        let cf = if unconstrained {
            &ca.unconstrained.family_passed
        } else {
            &ca.constrained.family_passed
        };
        let bf = if unconstrained {
            &ba.unconstrained.family_passed
        } else {
            &ba.constrained.family_passed
        };
        let mut cw = 0usize;
        let mut bw = 0usize;
        let mut cp = 0usize;
        let mut bp = 0usize;
        for f in 0..FAMILY_COUNT_V1 {
            if cf[f] {
                cp += 1;
            }
            if bf[f] {
                bp += 1;
            }
            if cf[f] && !bf[f] {
                cw += 1;
                family_diffs[f] += 1;
            } else if bf[f] && !cf[f] {
                bw += 1;
                family_diffs[f] -= 1;
            }
        }
        cand_fam_sum += cp;
        base_fam_sum += bp;
        pooled_cand_wins += cw;
        pooled_base_wins += bw;
        match cp.cmp(&bp) {
            std::cmp::Ordering::Greater => seeds_positive += 1,
            std::cmp::Ordering::Less => seeds_negative += 1,
            std::cmp::Ordering::Equal => {}
        }
        let mut sm = BTreeMap::new();
        sm.insert("seed_index".into(), JsonValue::Uint(s as u64));
        sm.insert("cand_families".into(), JsonValue::Uint(cp as u64));
        sm.insert("base_families".into(), JsonValue::Uint(bp as u64));
        sm.insert(
            "net_families".into(),
            JsonValue::Int((cp as i64) - (bp as i64)),
        );
        sm.insert("cand_wins".into(), JsonValue::Uint(cw as u64));
        sm.insert("base_wins".into(), JsonValue::Uint(bw as u64));
        sm.insert(
            "mcnemar_exact_p2_24fam".into(),
            JsonValue::Float(exact_mcnemar_two_sided(cw, bw)),
        );
        per_seed_arr.push(JsonValue::Object(sm));
    }

    let p2_clustered = exact_family_clustered_sign_flip_p2(&family_diffs);
    let (mean_delta, ci95_lo, lcb95, ci95_hi) =
        family_clustered_bootstrap_ci(&family_diffs, seed_count, boot_seed);
    let pooled_p2_secondary = exact_mcnemar_two_sided(pooled_cand_wins, pooled_base_wins);
    let mean_cand = (cand_fam_sum as f64) / (seed_count as f64);
    let mean_base = (base_fam_sum as f64) / (seed_count as f64);

    let mut out = BTreeMap::new();
    out.insert("label".into(), JsonValue::String(label.into()));
    out.insert("cand_role".into(), JsonValue::String(cand_role.into()));
    out.insert("base_role".into(), JsonValue::String(base_role.into()));
    out.insert(
        "mode".into(),
        JsonValue::String(if unconstrained {
            "unconstrained".into()
        } else {
            "constrained".into()
        }),
    );
    out.insert(
        "mean_cand_families_of_24".into(),
        JsonValue::Float(mean_cand),
    );
    out.insert(
        "mean_base_families_of_24".into(),
        JsonValue::Float(mean_base),
    );
    out.insert(
        "mean_family_rate_delta".into(),
        JsonValue::Float(mean_delta),
    );
    out.insert(
        "seeds_positive".into(),
        JsonValue::Uint(seeds_positive as u64),
    );
    out.insert(
        "seeds_negative".into(),
        JsonValue::Uint(seeds_negative as u64),
    );
    out.insert("seed_count".into(), JsonValue::Uint(seed_count as u64));
    out.insert(
        "family_clustered_exact_perm_p2".into(),
        JsonValue::Float(p2_clustered),
    );
    out.insert("bootstrap_ci95_low".into(), JsonValue::Float(ci95_lo));
    out.insert("bootstrap_95_lcb".into(), JsonValue::Float(lcb95));
    out.insert("bootstrap_ci95_high".into(), JsonValue::Float(ci95_hi));
    out.insert(
        "secondary_pooled_72_mcnemar_p2".into(),
        JsonValue::Float(pooled_p2_secondary),
    );
    out.insert(
        "pooled_cand_wins".into(),
        JsonValue::Uint(pooled_cand_wins as u64),
    );
    out.insert(
        "pooled_base_wins".into(),
        JsonValue::Uint(pooled_base_wins as u64),
    );
    out.insert(
        "family_sum_diffs_24".into(),
        JsonValue::Array(
            family_diffs
                .iter()
                .map(|&d| JsonValue::Int(d as i64))
                .collect(),
        ),
    );
    out.insert("per_seed".into(), JsonValue::Array(per_seed_arr));
    Ok((
        JsonValue::Object(out),
        mean_cand - mean_base,
        p2_clustered,
        seeds_positive,
        lcb95,
    ))
}

#[derive(Clone, Debug)]
pub struct GradedNobleLineageV1Bundle {
    pub aggregate_verdict_json: JsonValue,
    pub receipt_json: JsonValue,
    pub updated_ledger: LockboxLedger,
    pub summary_markdown: String,
}

pub fn grade_noble_lineage_v1_submission(
    manifest: &NobleLineageV1Manifest,
    contracts: &[SealedNobleContract],
    submission: &NobleLineageV1Submission,
    submission_sha256: &str,
    ledger: &LockboxLedger,
    consumed_at: &str,
) -> Result<GradedNobleLineageV1Bundle, String> {
    if submission.lockbox_id != manifest.lockbox_id {
        return Err(format!(
            "submission lockbox_id `{}` != manifest `{}`",
            submission.lockbox_id, manifest.lockbox_id
        ));
    }
    if contracts.len() != TOTAL_EPISODES_V1 {
        return Err(format!(
            "expected {TOTAL_EPISODES_V1} sealed contracts, got {}",
            contracts.len()
        ));
    }
    if submission.seed_count != REQUIRED_SEED_COUNT_V1 {
        return Err(format!(
            "expected {REQUIRED_SEED_COUNT_V1} seeds, got {}",
            submission.seed_count
        ));
    }

    // Strict single-use lockbox guard!
    match ledger.entries.get(&manifest.lockbox_id) {
        Some(entry) if entry.status == "sealed" => {}
        Some(entry) => {
            return Err(format!(
                "lockbox `{}` already `{}` (single-use replay refused; consumed_at={}, attempt={})",
                manifest.lockbox_id, entry.status, entry.consumed_at, entry.attempt_id
            ));
        }
        None => {
            return Err(format!(
                "lockbox `{}` not registered in lockbox ledger",
                manifest.lockbox_id
            ));
        }
    }

    let mut graded_arms: Vec<GradedArm> = Vec::with_capacity(submission.arms.len());
    let mut total_forged_claims = 0usize;
    for arm in &submission.arms {
        let mut resp_map: BTreeMap<String, &SubmittedNobleResponse> = BTreeMap::new();
        for r in &arm.responses {
            if resp_map.insert(r.task_id.clone(), r).is_some() {
                return Err(format!(
                    "duplicate task_id `{}` in arm `{}`",
                    r.task_id, arm.arm_id
                ));
            }
        }
        let unc = grade_single_mode(contracts, &resp_map, true)?;
        let con = grade_single_mode(contracts, &resp_map, false)?;
        total_forged_claims += unc.forged_claims + con.forged_claims;
        graded_arms.push(GradedArm {
            arm_id: arm.arm_id.clone(),
            seed_index: arm.seed_index,
            role: arm.role.clone(),
            unconstrained: unc,
            constrained: con,
        });
    }

    let mut seed_arms: BTreeMap<(usize, String), &GradedArm> = BTreeMap::new();
    let mut enum_arm_opt: Option<&GradedArm> = None;
    for ga in &graded_arms {
        if let Some(s) = ga.seed_index {
            if seed_arms.insert((s, ga.role.clone()), ga).is_some() {
                return Err(format!("duplicate (seed={s}, role={})", ga.role));
            }
        } else if ga.role == ARM_TYPED_ENUMERATIVE_BASELINE
            || ga.arm_id == ARM_TYPED_ENUMERATIVE_BASELINE
        {
            enum_arm_opt = Some(ga);
        }
    }

    for s in 0..submission.seed_count {
        for role in REQUIRED_PER_SEED_ROLES {
            if !seed_arms.contains_key(&(s, role.to_string())) {
                return Err(format!("missing required arm for seed {s} role `{role}`"));
            }
        }
    }
    let enum_arm = enum_arm_opt
        .ok_or_else(|| format!("missing required `{ARM_TYPED_ENUMERATIVE_BASELINE}` arm"))?;

    // Primary Unconstrained & Secondary Constrained Family-Level Comparisons
    let pair_defs: [(&str, &str, &str); 7] = [
        (
            "g1_vs_g0",
            SEED_ARM_GEN1_FLAT_LINEAGE,
            SEED_ARM_GEN0_BOOTSTRAP,
        ),
        (
            "g2_vs_g1",
            SEED_ARM_GEN2_FLAT_LINEAGE,
            SEED_ARM_GEN1_FLAT_LINEAGE,
        ),
        (
            "g3_vs_g2",
            SEED_ARM_GEN3_FLAT_LINEAGE,
            SEED_ARM_GEN2_FLAT_LINEAGE,
        ),
        (
            "g3_vs_g0",
            SEED_ARM_GEN3_FLAT_LINEAGE,
            SEED_ARM_GEN0_BOOTSTRAP,
        ),
        (
            "g3_vs_base",
            SEED_ARM_GEN3_FLAT_LINEAGE,
            SEED_ARM_BASE_FROZEN,
        ),
        (
            "g3_vs_ctrl_continued_bootstrap",
            SEED_ARM_GEN3_FLAT_LINEAGE,
            SEED_ARM_CTRL_CONTINUED_BOOTSTRAP,
        ),
        (
            "g3_vs_ctrl_frozen_gen0_producer",
            SEED_ARM_GEN3_FLAT_LINEAGE,
            SEED_ARM_CTRL_FROZEN_GEN0_PRODUCER,
        ),
    ];

    let mut unc_comps = BTreeMap::new();
    let mut con_comps = BTreeMap::new();

    let mut unc_g1_g0 = (0.0_f64, 1.0_f64, 0usize);
    let mut unc_g2_g1 = (0.0_f64, 1.0_f64, 0usize);
    let mut unc_g3_g2 = (0.0_f64, 1.0_f64, 0usize);
    let mut unc_g3_boot = (0.0_f64, 1.0_f64, 0usize);
    let mut unc_g3_frozen = (0.0_f64, 1.0_f64, 0usize);

    for (idx, (key, cand, base)) in pair_defs.iter().enumerate() {
        let (uj, diff_u, p2_u, pos_u, _) = compare_role_pair_across_seeds(
            key,
            cand,
            base,
            &seed_arms,
            submission.seed_count,
            true,
            manifest.seed ^ (idx as u64).wrapping_mul(0x9E37_79B9),
        )?;
        let (cj, _, _, _, _) = compare_role_pair_across_seeds(
            key,
            cand,
            base,
            &seed_arms,
            submission.seed_count,
            false,
            manifest.seed ^ 0x5555 ^ (idx as u64).wrapping_mul(0x9E37_79B9),
        )?;
        match *key {
            "g1_vs_g0" => unc_g1_g0 = (diff_u, p2_u, pos_u),
            "g2_vs_g1" => unc_g2_g1 = (diff_u, p2_u, pos_u),
            "g3_vs_g2" => unc_g3_g2 = (diff_u, p2_u, pos_u),
            "g3_vs_ctrl_continued_bootstrap" => unc_g3_boot = (diff_u, p2_u, pos_u),
            "g3_vs_ctrl_frozen_gen0_producer" => unc_g3_frozen = (diff_u, p2_u, pos_u),
            _ => {}
        }
        unc_comps.insert((*key).to_string(), uj);
        con_comps.insert((*key).to_string(), cj);
    }

    // G3 vs Typed Enumerative Baseline (family-level complementarity & paired test across 3 seeds)
    let enum_fam = &enum_arm.unconstrained.family_passed;
    let enum_fam_count = enum_fam.iter().filter(|&&b| b).count();
    let mut g3_vs_enum_diffs = vec![0i32; FAMILY_COUNT_V1];
    let mut g3_enum_per_seed = Vec::new();
    let mut g3_beats_or_complements_enum_seeds = 0usize;
    for s in 0..submission.seed_count {
        let g3 = seed_arms
            .get(&(s, SEED_ARM_GEN3_FLAT_LINEAGE.to_string()))
            .unwrap();
        let g3_fam = &g3.unconstrained.family_passed;
        let mut g3_only = 0usize;
        let mut enum_only = 0usize;
        let mut both = 0usize;
        for f in 0..FAMILY_COUNT_V1 {
            match (g3_fam[f], enum_fam[f]) {
                (true, true) => both += 1,
                (true, false) => {
                    g3_only += 1;
                    g3_vs_enum_diffs[f] += 1;
                }
                (false, true) => {
                    enum_only += 1;
                    g3_vs_enum_diffs[f] -= 1;
                }
                (false, false) => {}
            }
        }
        let g3_cnt = g3_only + both;
        let union_cnt = g3_only + enum_only + both;
        if g3_cnt > enum_fam_count || union_cnt > enum_fam_count {
            g3_beats_or_complements_enum_seeds += 1;
        }
        let mut sm = BTreeMap::new();
        sm.insert("seed_index".into(), JsonValue::Uint(s as u64));
        sm.insert(
            "g3_unconstrained_families".into(),
            JsonValue::Uint(g3_cnt as u64),
        );
        sm.insert(
            "enum_families".into(),
            JsonValue::Uint(enum_fam_count as u64),
        );
        sm.insert("g3_only_families".into(), JsonValue::Uint(g3_only as u64));
        sm.insert(
            "enum_only_families".into(),
            JsonValue::Uint(enum_only as u64),
        );
        sm.insert("both_families".into(), JsonValue::Uint(both as u64));
        sm.insert("union_families".into(), JsonValue::Uint(union_cnt as u64));
        sm.insert(
            "mcnemar_exact_p2_24fam".into(),
            JsonValue::Float(exact_mcnemar_two_sided(g3_only, enum_only)),
        );
        g3_enum_per_seed.push(JsonValue::Object(sm));
    }
    let p2_g3_enum = exact_family_clustered_sign_flip_p2(&g3_vs_enum_diffs);
    let (mean_d_enum, ci_lo_e, lcb_e, ci_hi_e) = family_clustered_bootstrap_ci(
        &g3_vs_enum_diffs,
        submission.seed_count,
        manifest.seed ^ 0xE400,
    );
    let mut g3_vs_enum_obj = BTreeMap::new();
    g3_vs_enum_obj.insert(
        "enum_families_of_24".into(),
        JsonValue::Uint(enum_fam_count as u64),
    );
    g3_vs_enum_obj.insert(
        "family_clustered_exact_perm_p2".into(),
        JsonValue::Float(p2_g3_enum),
    );
    g3_vs_enum_obj.insert(
        "mean_family_rate_delta".into(),
        JsonValue::Float(mean_d_enum),
    );
    g3_vs_enum_obj.insert("bootstrap_ci95_low".into(), JsonValue::Float(ci_lo_e));
    g3_vs_enum_obj.insert("bootstrap_95_lcb".into(), JsonValue::Float(lcb_e));
    g3_vs_enum_obj.insert("bootstrap_ci95_high".into(), JsonValue::Float(ci_hi_e));
    g3_vs_enum_obj.insert(
        "seeds_beating_or_complementing_enum".into(),
        JsonValue::Uint(g3_beats_or_complements_enum_seeds as u64),
    );
    g3_vs_enum_obj.insert("per_seed".into(), JsonValue::Array(g3_enum_per_seed));

    // Per-family metadata table (exact min_idiom_edit_distance and min_token_levenshtein!)
    let mut family_meta = Vec::with_capacity(FAMILY_COUNT_V1);
    for f in 0..FAMILY_COUNT_V1 {
        let c = contracts
            .iter()
            .find(|c| c.family_index == f && c.variant_index == 0)
            .ok_or_else(|| format!("missing contract for family {f}"))?;
        let mut fm = BTreeMap::new();
        fm.insert("family_index".into(), JsonValue::Uint(f as u64));
        fm.insert("family_id".into(), JsonValue::String(c.family_id.clone()));
        fm.insert(
            "idiom_tuple".into(),
            JsonValue::Array(
                c.idiom_tuple
                    .iter()
                    .map(|s| JsonValue::String(s.clone()))
                    .collect(),
            ),
        );
        fm.insert(
            "min_idiom_edit_distance_vs_train_forge".into(),
            JsonValue::Uint(c.min_idiom_edit_distance as u64),
        );
        fm.insert(
            "min_token_levenshtein_vs_train_forge".into(),
            JsonValue::Uint(c.min_token_levenshtein as u64),
        );
        family_meta.push(JsonValue::Object(fm));
    }

    // Lockbox-side clauses check (clauses (a), (b), (d), and 0 forged claims)
    let t01_pos = unc_g1_g0.0 > 0.0 && unc_g1_g0.2 >= 2;
    let t12_pos = unc_g2_g1.0 > 0.0 && unc_g2_g1.2 >= 2;
    let t23_pos = unc_g3_g2.0 > 0.0 && unc_g3_g2.2 >= 2;
    let two_successive_transitions_improve = t12_pos && (t01_pos || t23_pos);
    let beats_boot_ctrl = unc_g3_boot.0 > 0.0 && unc_g3_boot.1 < 0.05 && unc_g3_boot.2 >= 2;
    let beats_frozen_g0_ctrl =
        unc_g3_frozen.0 > 0.0 && unc_g3_frozen.1 < 0.05 && unc_g3_frozen.2 >= 2;
    let beats_or_complements_enum = g3_beats_or_complements_enum_seeds >= 2;
    let lockbox_external_decision = if two_successive_transitions_improve
        && beats_boot_ctrl
        && beats_frozen_g0_ctrl
        && beats_or_complements_enum
        && total_forged_claims == 0
    {
        "LOCKBOX_PASS_EXTERNAL_LINEAGE"
    } else if beats_boot_ctrl && total_forged_claims == 0 {
        "LOCKBOX_PARTIAL_SELF_TRAINING"
    } else {
        "LOCKBOX_NO_ADVANCE"
    };

    // Role-level 3-seed mean table
    let mut role_means = BTreeMap::new();
    for role in REQUIRED_PER_SEED_ROLES {
        let mut unc_fams = Vec::new();
        let mut con_fams = Vec::new();
        let mut unc_tasks = Vec::new();
        let mut con_tasks = Vec::new();
        for s in 0..submission.seed_count {
            let ga = seed_arms.get(&(s, role.to_string())).unwrap();
            unc_fams.push(
                ga.unconstrained
                    .family_passed
                    .iter()
                    .filter(|&&b| b)
                    .count(),
            );
            con_fams.push(ga.constrained.family_passed.iter().filter(|&&b| b).count());
            unc_tasks.push(ga.unconstrained.task_passed.iter().filter(|&&b| b).count());
            con_tasks.push(ga.constrained.task_passed.iter().filter(|&&b| b).count());
        }
        let mut rm = BTreeMap::new();
        rm.insert(
            "unconstrained_families_per_seed".into(),
            JsonValue::Array(
                unc_fams
                    .iter()
                    .map(|&v| JsonValue::Uint(v as u64))
                    .collect(),
            ),
        );
        rm.insert(
            "unconstrained_mean_families".into(),
            JsonValue::Float(
                (unc_fams.iter().sum::<usize>() as f64) / (submission.seed_count as f64),
            ),
        );
        rm.insert(
            "constrained_families_per_seed".into(),
            JsonValue::Array(
                con_fams
                    .iter()
                    .map(|&v| JsonValue::Uint(v as u64))
                    .collect(),
            ),
        );
        rm.insert(
            "constrained_mean_families".into(),
            JsonValue::Float(
                (con_fams.iter().sum::<usize>() as f64) / (submission.seed_count as f64),
            ),
        );
        rm.insert(
            "unconstrained_tasks_per_seed".into(),
            JsonValue::Array(
                unc_tasks
                    .iter()
                    .map(|&v| JsonValue::Uint(v as u64))
                    .collect(),
            ),
        );
        rm.insert(
            "constrained_tasks_per_seed".into(),
            JsonValue::Array(
                con_tasks
                    .iter()
                    .map(|&v| JsonValue::Uint(v as u64))
                    .collect(),
            ),
        );
        role_means.insert(role.to_string(), JsonValue::Object(rm));
    }

    let mut arm_summaries = Vec::with_capacity(graded_arms.len());
    for ga in &graded_arms {
        let mut ao = BTreeMap::new();
        ao.insert("arm_id".into(), JsonValue::String(ga.arm_id.clone()));
        ao.insert(
            "seed_index".into(),
            match ga.seed_index {
                Some(s) => JsonValue::Uint(s as u64),
                None => JsonValue::Null,
            },
        );
        ao.insert("role".into(), JsonValue::String(ga.role.clone()));
        ao.insert("unconstrained".into(), mode_eval_to_json(&ga.unconstrained));
        ao.insert("constrained".into(), mode_eval_to_json(&ga.constrained));
        arm_summaries.push(JsonValue::Object(ao));
    }

    let mut gates_obj = BTreeMap::new();
    gates_obj.insert(
        "g0_to_g1_improves_unmasked".into(),
        JsonValue::Bool(t01_pos),
    );
    gates_obj.insert(
        "g1_to_g2_improves_unmasked".into(),
        JsonValue::Bool(t12_pos),
    );
    gates_obj.insert(
        "g2_to_g3_improves_unmasked".into(),
        JsonValue::Bool(t23_pos),
    );
    gates_obj.insert(
        "two_successive_transitions_improve_unmasked".into(),
        JsonValue::Bool(two_successive_transitions_improve),
    );
    gates_obj.insert(
        "g3_beats_continued_bootstrap_ctrl".into(),
        JsonValue::Bool(beats_boot_ctrl),
    );
    gates_obj.insert(
        "g3_beats_frozen_gen0_producer_ctrl".into(),
        JsonValue::Bool(beats_frozen_g0_ctrl),
    );
    gates_obj.insert(
        "g3_beats_or_complements_typed_enum".into(),
        JsonValue::Bool(beats_or_complements_enum),
    );
    gates_obj.insert(
        "zero_forged_claims".into(),
        JsonValue::Bool(total_forged_claims == 0),
    );

    let mut verdict_obj = BTreeMap::new();
    verdict_obj.insert(
        "schema_version".into(),
        JsonValue::String(NOBLE_LINEAGE_V1_VERDICT_SCHEMA.into()),
    );
    verdict_obj.insert(
        "lockbox_id".into(),
        JsonValue::String(manifest.lockbox_id.clone()),
    );
    verdict_obj.insert(
        "attempt_id".into(),
        JsonValue::String(submission.attempt_id.clone()),
    );
    verdict_obj.insert(
        "decision".into(),
        JsonValue::String(lockbox_external_decision.into()),
    );
    verdict_obj.insert("consumed_at".into(), JsonValue::String(consumed_at.into()));
    verdict_obj.insert(
        "model_label".into(),
        JsonValue::String(submission.model_label.clone()),
    );
    verdict_obj.insert(
        "device_name".into(),
        JsonValue::String(submission.device_name.clone()),
    );
    verdict_obj.insert(
        "family_count".into(),
        JsonValue::Uint(FAMILY_COUNT_V1 as u64),
    );
    verdict_obj.insert(
        "variants_per_family".into(),
        JsonValue::Uint(VARIANTS_PER_FAMILY_V1 as u64),
    );
    verdict_obj.insert(
        "total_episodes".into(),
        JsonValue::Uint(TOTAL_EPISODES_V1 as u64),
    );
    verdict_obj.insert(
        "total_hidden_tests_per_arm_mode".into(),
        JsonValue::Uint(TOTAL_HIDDEN_TESTS_V1 as u64),
    );
    verdict_obj.insert(
        "min_idiom_edit_distance_vs_train_forge".into(),
        JsonValue::Uint(manifest.min_idiom_edit_distance_vs_train_forge as u64),
    );
    verdict_obj.insert(
        "min_token_levenshtein_vs_train_forge".into(),
        JsonValue::Uint(manifest.min_token_levenshtein_vs_train_forge as u64),
    );
    verdict_obj.insert(
        "total_forged_claims_all_arms".into(),
        JsonValue::Uint(total_forged_claims as u64),
    );
    verdict_obj.insert("lockbox_gates".into(), JsonValue::Object(gates_obj));
    verdict_obj.insert("role_3seed_summary".into(), JsonValue::Object(role_means));
    verdict_obj.insert(
        "paired_comparisons_unconstrained".into(),
        JsonValue::Object(unc_comps),
    );
    verdict_obj.insert(
        "paired_comparisons_constrained".into(),
        JsonValue::Object(con_comps),
    );
    verdict_obj.insert(
        "g3_vs_typed_enumerative_baseline".into(),
        JsonValue::Object(g3_vs_enum_obj),
    );
    verdict_obj.insert("family_metadata_24".into(), JsonValue::Array(family_meta));
    verdict_obj.insert("arms".into(), JsonValue::Array(arm_summaries));
    let aggregate_verdict_json = JsonValue::Object(verdict_obj);
    let verdict_sha = sha256_hex(to_pretty_string(&aggregate_verdict_json).as_bytes());

    let mut receipt_obj = BTreeMap::new();
    receipt_obj.insert(
        "schema_version".into(),
        JsonValue::String(NOBLE_LINEAGE_V1_RECEIPT_SCHEMA.into()),
    );
    receipt_obj.insert(
        "lockbox_id".into(),
        JsonValue::String(manifest.lockbox_id.clone()),
    );
    receipt_obj.insert(
        "attempt_id".into(),
        JsonValue::String(submission.attempt_id.clone()),
    );
    receipt_obj.insert(
        "decision".into(),
        JsonValue::String(lockbox_external_decision.into()),
    );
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
         - Decision: **{}** (`24` unseen families >= `{}` idiom edits, `48` tasks, `6,144` hidden BV64 tests/arm, `3` seeds)\n\
         - Unmasked Family-Level Transitions (3-seed mean delta): `G0->G1` `{:+.2}` ({}/3 seeds), `G1->G2` `{:+.2}` ({}/3 seeds), `G2->G3` `{:+.2}` ({}/3 seeds)\n\
         - Unmasked `G3` vs Controls (family-clustered exact perm `p_2`): vs `continued_bootstrap` `{:+.2}` (`p_2={:.4e}`, {}/3 seeds); vs `frozen_gen0_producer` `{:+.2}` (`p_2={:.4e}`, {}/3 seeds)\n\
         - Equal-Budget `typed_enumerative_baseline`: `{}/24` families (`G3` beats/complements in `{}/3` seeds)\n\
         - Forged claims (all arms): `{}` | Model: `{}` on `{}`\n",
        manifest.lockbox_id,
        lockbox_external_decision,
        manifest.min_idiom_edit_distance_vs_train_forge,
        unc_g1_g0.0,
        unc_g1_g0.2,
        unc_g2_g1.0,
        unc_g2_g1.2,
        unc_g3_g2.0,
        unc_g3_g2.2,
        unc_g3_boot.0,
        unc_g3_boot.1,
        unc_g3_boot.2,
        unc_g3_frozen.0,
        unc_g3_frozen.1,
        unc_g3_frozen.2,
        enum_fam_count,
        g3_beats_or_complements_enum_seeds,
        total_forged_claims,
        submission.model_label,
        submission.device_name,
    );

    Ok(GradedNobleLineageV1Bundle {
        aggregate_verdict_json,
        receipt_json,
        updated_ledger,
        summary_markdown,
    })
}

// ---------------------------------------------------------------------------
// JSON Field Helpers
// ---------------------------------------------------------------------------

fn parse_i64_4(v: &JsonValue) -> Result<[i64; 4], String> {
    let arr = v
        .as_array()
        .ok_or_else(|| "expected 4-element i64 array".to_string())?;
    if arr.len() != 4 {
        return Err(format!("expected 4 i64 elements, got {}", arr.len()));
    }
    Ok([
        arr[0].as_i64().ok_or("elem 0 i64")?,
        arr[1].as_i64().ok_or("elem 1 i64")?,
        arr[2].as_i64().ok_or("elem 2 i64")?,
        arr[3].as_i64().ok_or("elem 3 i64")?,
    ])
}

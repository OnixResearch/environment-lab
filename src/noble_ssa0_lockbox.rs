#![forbid(unsafe_code)]

//! Independent single-use blind external lockbox (`envlab-noble-ssa0-lockbox-v1`)
//! for `noble-ssa/0` BitVec-64 synthesis evaluation (`OnixResearch/rsi-lab`).
//!
//! Pure Rust core, zero external dependencies, `#![forbid(unsafe_code)]`.
//!
//! Key invariants:
//! - **Disjoint Procedural Families & Seed Domain (`seed_domain = "envlab_noble_ssa0_lockbox_v1"`):**
//!   6 unseen procedural `noble-ssa/0` BitVec-64 synthesis families x 8 cohorts = 48 blind tasks
//!   (`6,144` independent hidden BV64 checks per arm), completely disjoint from `rsi-lab`'s
//!   DEV/EVAL families and seeds.
//! - **Strictly Stripped Public Export (`expected == {}`, `hidden_vectors == []`):**
//!   `public_tasks.json` exposes ONLY `task_id`, `cohort_index`, `episode_index`, opaque `fn_name`,
//!   `param_names`, self-contained BitVec-64 `spec_text`, 3 compact `public_checks`,
//!   `expected: {}`, and `hidden_vectors: []` — zero reference SSA code, zero hidden vectors,
//!   zero hidden outputs, and zero family identifiers.
//! - **Independent Pure-Rust BV64 `noble-ssa/0` Parser, SSA Checker & 128-Vector Oracle Grader:**
//!   Verifies all 16 `noble-ssa/0` opcodes with exact wrapping 64-bit two's-complement semantics
//!   and `& 63` shift-count masking, returning strictly aggregate-only verdicts (zero per-task
//!   or hidden-vector leakage).
//! - **Strict Single-Use Lockbox Consumption:**
//!   Consuming a lockbox transitions its ledger entry from `sealed` to `consumed`; any 2nd replay
//!   of the same lockbox ID or population fails closed with an error (CLI exit code `!= 0`).
//! - **Additive `extra_arms` (3+ arm single-use pass):** an optional submission field
//!   `extra_arms: [{arm_id, model_sha256, responses}]` is graded against the same sealed hidden
//!   vectors in the same single-use pass (strict `N == planned_episodes`, forged-claim counting);
//!   the verdict gains an aggregate-only `extra_arm_comparisons` array (omitted when empty, so
//!   legacy 2-arm submissions grade byte-identically).

use crate::json::{parse_bounded_bytes, to_pretty_string, JsonValue, ParseLimits};
use crate::json::{req_str, req_u64, req_usize};
use crate::rsi::{LockboxConsumptionReceipt, LockboxLedger};
use crate::sha256::sha256_hex;
use crate::stats::{evaluate_paired_cohorts, CohortPairedSummary, PairedCounts, PairedTestResult};
use std::collections::{BTreeMap, BTreeSet};

pub const NOBLE_SSA0_LOCKBOX_ID: &str = "envlab-noble-ssa0-lockbox-v1";
pub const NOBLE_SSA0_SEED_DOMAIN: &str = "envlab_noble_ssa0_lockbox_v1";

pub const NOBLE_SSA0_MANIFEST_SCHEMA: &str = "environment-lab.noble-ssa0-manifest.v1";
pub const NOBLE_SSA0_PUBLIC_SCHEMA: &str = "environment-lab.noble-ssa0-public-tasks.v1";
pub const NOBLE_SSA0_SEALED_SCHEMA: &str = "environment-lab.noble-ssa0-sealed-contracts.v1";
pub const NOBLE_SSA0_EXPORT_RECEIPT_SCHEMA: &str = "environment-lab.noble-ssa0-export-receipt.v1";
pub const NOBLE_SSA0_SUBMISSION_SCHEMA: &str = "environment-lab.noble-ssa0-submission.v1";
pub const NOBLE_SSA0_VERDICT_SCHEMA: &str = "environment-lab.noble-ssa0-verdict.v1";
pub const NOBLE_SSA0_RECEIPT_SCHEMA: &str = "environment-lab.noble-ssa0-receipt.v1";

pub const COHORT_COUNT: usize = 8;
pub const EPISODES_PER_COHORT: usize = 6;
pub const TOTAL_EPISODES: usize = COHORT_COUNT * EPISODES_PER_COHORT; // 48
pub const PUBLIC_CHECKS_PER_TASK: usize = 3;
pub const HIDDEN_VECTORS_PER_TASK: usize = 128;
pub const TOTAL_HIDDEN_TESTS: usize = TOTAL_EPISODES * HIDDEN_VECTORS_PER_TASK; // 6144
pub const MAX_SSA_INSTRS: usize = 256;

pub const FAMILY_ROT_XOR_BLEND: &str = "envlab_rot_xor_blend";
pub const FAMILY_SIGNED_ABS_OFFSET: &str = "envlab_signed_abs_offset";
pub const FAMILY_UNSIGNED_MIN_MIX: &str = "envlab_unsigned_min_mix";
pub const FAMILY_BIT_SELECT_MUX: &str = "envlab_bit_select_mux";
pub const FAMILY_QUAD_CHAIN_FOLD: &str = "envlab_quad_chain_fold";
pub const FAMILY_CLAMPED_SIGN_MUX: &str = "envlab_clamped_sign_mux";

pub const ALL_LOCKBOX_FAMILIES: [&str; 6] = [
    FAMILY_ROT_XOR_BLEND,
    FAMILY_SIGNED_ABS_OFFSET,
    FAMILY_UNSIGNED_MIN_MIX,
    FAMILY_BIT_SELECT_MUX,
    FAMILY_QUAD_CHAIN_FOLD,
    FAMILY_CLAMPED_SIGN_MUX,
];

/// Known `rsi-lab` DEV + EVAL family identifiers; lockbox families must remain 100% disjoint.
pub const RSI_LAB_DISJOINT_DEV_EVAL_FAMILIES: [&str; 12] = [
    "ssa_noncomm_sub_order",
    "ssa_xor_affine_mix",
    "ssa_shift_mask_pack",
    "ssa_select_branch_flip",
    "ssa_neg_not_complement",
    "ssa_redef_register_fix",
    "ssa_undef_register_fix",
    "ssa_bad_op_replace",
    "eval_unsigned_clamp_sel",
    "eval_ashr_sign_fold",
    "eval_eq_mask_dispatch",
    "eval_poly_horner_chain",
];

// ---------------------------------------------------------------------------
// Deterministic Domain-Separated SplitMix64 PRNG
// ---------------------------------------------------------------------------

struct Rng64(u64);

impl Rng64 {
    fn from_domain(tag: &str) -> Self {
        Self(seed_u64_from_tag(tag))
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_i64(&mut self) -> i64 {
        self.next_u64() as i64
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

fn seed_u64_from_tag(tag: &str) -> u64 {
    let hex = sha256_hex(tag.as_bytes());
    u64::from_str_radix(&hex[..16], 16).expect("sha256 hex prefix is valid u64")
}

fn valid_lockbox_id(id: &str) -> bool {
    (1..=96).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

fn is_hex64(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

// ---------------------------------------------------------------------------
// Independent Exact 64-bit BitVec `noble-ssa/0` Parser, Checker & Evaluator
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SsaErrorCode {
    ENone,
    ESsaParse,
    ESsaRedef,
    ESsaUndefVar,
    ESsaBadOp,
    ESsaMissingRet,
    ESsaPublicFail,
    ESsaHiddenFail,
}

impl SsaErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ENone => "E_NONE",
            Self::ESsaParse => "E_SSA_PARSE",
            Self::ESsaRedef => "E_SSA_REDEF",
            Self::ESsaUndefVar => "E_SSA_UNDEF_VAR",
            Self::ESsaBadOp => "E_SSA_BAD_OP",
            Self::ESsaMissingRet => "E_SSA_MISSING_RET",
            Self::ESsaPublicFail => "E_SSA_PUBLIC_FAIL",
            Self::ESsaHiddenFail => "E_SSA_HIDDEN_FAIL",
        }
    }

    pub fn all() -> [Self; 8] {
        [
            Self::ENone,
            Self::ESsaParse,
            Self::ESsaRedef,
            Self::ESsaUndefVar,
            Self::ESsaBadOp,
            Self::ESsaMissingRet,
            Self::ESsaPublicFail,
            Self::ESsaHiddenFail,
        ]
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SsaError {
    pub code: SsaErrorCode,
    pub detail: String,
    pub line_no: usize,
}

impl SsaError {
    fn new(code: SsaErrorCode, detail: impl Into<String>, line_no: usize) -> Self {
        Self {
            code,
            detail: detail.into(),
            line_no,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SsaOp {
    Add,
    Sub,
    Mul,
    And,
    Or,
    Xor,
    Shl,
    Lshr,
    Ashr,
    Eq,
    Lt,
    Gt,
    Ult,
    Neg,
    Not,
    Select,
}

impl SsaOp {
    pub fn parse(tok: &str) -> Option<(Self, usize)> {
        match tok {
            "i64.add" => Some((Self::Add, 2)),
            "i64.sub" => Some((Self::Sub, 2)),
            "i64.mul" => Some((Self::Mul, 2)),
            "i64.and" => Some((Self::And, 2)),
            "i64.or" => Some((Self::Or, 2)),
            "i64.xor" => Some((Self::Xor, 2)),
            "i64.shl" => Some((Self::Shl, 2)),
            "i64.shr" | "i64.lshr" => Some((Self::Lshr, 2)),
            "i64.ashr" => Some((Self::Ashr, 2)),
            "i64.eq" => Some((Self::Eq, 2)),
            "i64.lt" => Some((Self::Lt, 2)),
            "i64.gt" => Some((Self::Gt, 2)),
            "i64.ult" => Some((Self::Ult, 2)),
            "i64.neg" => Some((Self::Neg, 1)),
            "i64.not" => Some((Self::Not, 1)),
            "i64.select" => Some((Self::Select, 3)),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SsaOperand {
    Var(String),
    Imm(i64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SsaInstr {
    pub dst: String,
    pub op: SsaOp,
    pub args: Vec<SsaOperand>,
    pub line_no: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SsaFunction {
    pub name: String,
    pub params: Vec<String>,
    pub instrs: Vec<SsaInstr>,
    pub ret_operand: SsaOperand,
}

fn is_valid_ident(s: &str) -> bool {
    let mut chars = s.bytes();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == b'_')
        && chars.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn is_valid_reg(s: &str) -> bool {
    s.strip_prefix('%').is_some_and(is_valid_ident)
}

fn strip_comment(line: &str) -> &str {
    let mut end = line.len();
    if let Some(idx) = line.find("//") {
        end = end.min(idx);
    }
    if let Some(idx) = line.find('#') {
        end = end.min(idx);
    }
    line[..end].trim()
}

fn parse_i64_literal(tok: &str, line_no: usize) -> Result<i64, SsaError> {
    let t = tok.trim();
    if t.is_empty() {
        return Err(SsaError::new(
            SsaErrorCode::ESsaParse,
            "empty integer literal",
            line_no,
        ));
    }
    let (neg, rest) = if let Some(r) = t.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = t.strip_prefix('+') {
        (false, r)
    } else {
        (false, t)
    };
    let (radix, digits) =
        if let Some(h) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
            (16, h)
        } else if let Some(b) = rest.strip_prefix("0b").or_else(|| rest.strip_prefix("0B")) {
            (2, b)
        } else if let Some(o) = rest.strip_prefix("0o").or_else(|| rest.strip_prefix("0O")) {
            (8, o)
        } else {
            (10, rest)
        };
    if digits.is_empty() {
        return Err(SsaError::new(
            SsaErrorCode::ESsaParse,
            format!("invalid integer literal `{tok}`"),
            line_no,
        ));
    }
    let mag = u64::from_str_radix(digits, radix).map_err(|_| {
        SsaError::new(
            SsaErrorCode::ESsaParse,
            format!("invalid or out-of-range 64-bit literal `{tok}`"),
            line_no,
        )
    })?;
    if neg {
        const I64_MIN_MAG: u64 = 1u64 << 63;
        if mag > I64_MIN_MAG {
            return Err(SsaError::new(
                SsaErrorCode::ESsaParse,
                format!("negative literal `{tok}` outside signed i64 range"),
                line_no,
            ));
        }
        Ok((0u64.wrapping_sub(mag)) as i64)
    } else {
        // Unsigned literals up to u64::MAX wrap to i64 matching BitVec 64 semantics.
        Ok(mag as i64)
    }
}

fn parse_operand(raw: &str, line_no: usize) -> Result<SsaOperand, SsaError> {
    let tok = raw.trim();
    if tok.is_empty() {
        return Err(SsaError::new(
            SsaErrorCode::ESsaParse,
            "empty operand",
            line_no,
        ));
    }
    if tok.starts_with('%') {
        if !is_valid_reg(tok) {
            return Err(SsaError::new(
                SsaErrorCode::ESsaParse,
                format!("invalid SSA register `{tok}`"),
                line_no,
            ));
        }
        Ok(SsaOperand::Var(tok.to_string()))
    } else {
        Ok(SsaOperand::Imm(parse_i64_literal(tok, line_no)?))
    }
}

fn split_operands(raw_args: &str) -> Vec<&str> {
    let trimmed = raw_args.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if trimmed.contains(',') {
        trimmed.split(',').map(str::trim).collect()
    } else {
        trimmed.split_whitespace().collect()
    }
}

/// Parse and statically validate a `noble-ssa/0` scalar `i64` function.
///
/// Enforces:
/// - Single function header `fn <name>(%a: i64, ...) -> i64 {` and closing `}`.
/// - Strict single-assignment SSA (`E_SSA_REDEF` on duplicate param or register).
/// - Strict define-before-use (`E_SSA_UNDEF_VAR` on undefined register).
/// - Exact 16-op `noble-ssa/0` opcode & arity check (`E_SSA_BAD_OP`).
/// - Explicit terminal `ret <operand>` (`E_SSA_MISSING_RET`) and finite instruction cap.
pub fn parse_noble_ssa(src: &str) -> Result<SsaFunction, SsaError> {
    if src.trim().is_empty() {
        return Err(SsaError::new(
            SsaErrorCode::ESsaParse,
            "empty noble-ssa/0 source",
            0,
        ));
    }
    let mut cleaned: Vec<(usize, &str)> = Vec::new();
    for (idx, raw_line) in src.lines().enumerate() {
        let code = strip_comment(raw_line);
        if !code.is_empty() {
            cleaned.push((idx + 1, code));
        }
    }
    if cleaned.len() < 2 {
        return Err(SsaError::new(
            SsaErrorCode::ESsaParse,
            "incomplete function block",
            1,
        ));
    }

    let (hdr_line, hdr) = cleaned[0];
    let after_fn = hdr
        .strip_prefix("fn")
        .filter(|rest| rest.starts_with(char::is_whitespace))
        .map(str::trim_start)
        .ok_or_else(|| {
            SsaError::new(
                SsaErrorCode::ESsaParse,
                format!("invalid function header `{hdr}`"),
                hdr_line,
            )
        })?;
    let open_paren = after_fn.find('(').ok_or_else(|| {
        SsaError::new(
            SsaErrorCode::ESsaParse,
            "missing `(` in function header",
            hdr_line,
        )
    })?;
    let fn_name = after_fn[..open_paren].trim();
    if !is_valid_ident(fn_name) {
        return Err(SsaError::new(
            SsaErrorCode::ESsaParse,
            format!("invalid function name `{fn_name}`"),
            hdr_line,
        ));
    }
    let after_open = &after_fn[open_paren + 1..];
    let close_paren = after_open.find(')').ok_or_else(|| {
        SsaError::new(
            SsaErrorCode::ESsaParse,
            "missing `)` in function header",
            hdr_line,
        )
    })?;
    let raw_params = after_open[..close_paren].trim();
    let tail = after_open[close_paren + 1..].trim();
    let after_arrow = tail.strip_prefix("->").map(str::trim).ok_or_else(|| {
        SsaError::new(
            SsaErrorCode::ESsaParse,
            "missing `-> i64 {` in function header",
            hdr_line,
        )
    })?;
    let after_ty = after_arrow
        .strip_prefix("i64")
        .map(str::trim)
        .ok_or_else(|| {
            SsaError::new(
                SsaErrorCode::ESsaParse,
                "function return type must be `i64`",
                hdr_line,
            )
        })?;
    if after_ty != "{" {
        return Err(SsaError::new(
            SsaErrorCode::ESsaParse,
            "function header must end with `{`",
            hdr_line,
        ));
    }

    let (close_line, close_tok) = cleaned[cleaned.len() - 1];
    if close_tok != "}" {
        return Err(SsaError::new(
            SsaErrorCode::ESsaParse,
            format!("function must terminate with `}}`, found `{close_tok}`"),
            close_line,
        ));
    }

    let mut params = Vec::new();
    let mut defined: BTreeSet<String> = BTreeSet::new();
    if !raw_params.is_empty() {
        for p_raw in raw_params.split(',') {
            let p_trim = p_raw.trim();
            let (pname, pty) = p_trim.split_once(':').ok_or_else(|| {
                SsaError::new(
                    SsaErrorCode::ESsaParse,
                    format!("invalid parameter declaration `{p_trim}`"),
                    hdr_line,
                )
            })?;
            let pname = pname.trim();
            let pty = pty.trim();
            if !is_valid_reg(pname) || pty != "i64" {
                return Err(SsaError::new(
                    SsaErrorCode::ESsaParse,
                    format!("invalid parameter `{p_trim}` (expected `%name: i64`)"),
                    hdr_line,
                ));
            }
            if !defined.insert(pname.to_string()) {
                return Err(SsaError::new(
                    SsaErrorCode::ESsaRedef,
                    format!("duplicate parameter register `{pname}`"),
                    hdr_line,
                ));
            }
            params.push(pname.to_string());
        }
    }

    let mut instrs = Vec::new();
    let mut ret_operand: Option<SsaOperand> = None;

    for &(line_no, stmt) in &cleaned[1..cleaned.len() - 1] {
        if ret_operand.is_some() {
            return Err(SsaError::new(
                SsaErrorCode::ESsaParse,
                "unreachable statement after `ret`",
                line_no,
            ));
        }
        if let Some(ret_rest) = stmt
            .strip_prefix("ret")
            .filter(|r| r.starts_with(char::is_whitespace))
        {
            let opnd = parse_operand(ret_rest.trim(), line_no)?;
            if let SsaOperand::Var(ref v) = opnd {
                if !defined.contains(v) {
                    return Err(SsaError::new(
                        SsaErrorCode::ESsaUndefVar,
                        format!("undefined register `{v}` in ret"),
                        line_no,
                    ));
                }
            }
            ret_operand = Some(opnd);
            continue;
        }

        if instrs.len() >= MAX_SSA_INSTRS {
            return Err(SsaError::new(
                SsaErrorCode::ESsaParse,
                format!("instruction count exceeds MAX_SSA_INSTRS ({MAX_SSA_INSTRS})"),
                line_no,
            ));
        }

        let (lhs, rhs) = stmt.split_once('=').ok_or_else(|| {
            SsaError::new(
                SsaErrorCode::ESsaParse,
                format!("invalid SSA statement `{stmt}`"),
                line_no,
            )
        })?;
        let dst = lhs.trim();
        if !is_valid_reg(dst) {
            return Err(SsaError::new(
                SsaErrorCode::ESsaParse,
                format!("invalid destination register `{dst}`"),
                line_no,
            ));
        }
        if defined.contains(dst) {
            return Err(SsaError::new(
                SsaErrorCode::ESsaRedef,
                format!("SSA register `{dst}` redefined"),
                line_no,
            ));
        }
        let rhs_trim = rhs.trim();
        let (op_name, raw_args) = match rhs_trim.find(char::is_whitespace) {
            Some(idx) => (&rhs_trim[..idx], rhs_trim[idx..].trim()),
            None => (rhs_trim, ""),
        };
        let Some((op, expected_arity)) = SsaOp::parse(op_name) else {
            return Err(SsaError::new(
                SsaErrorCode::ESsaBadOp,
                format!("unsupported noble-ssa/0 opcode `{op_name}`"),
                line_no,
            ));
        };
        let arg_toks = split_operands(raw_args);
        if arg_toks.len() != expected_arity {
            return Err(SsaError::new(
                SsaErrorCode::ESsaBadOp,
                format!(
                    "opcode `{op_name}` expects {expected_arity} operands, got {}",
                    arg_toks.len()
                ),
                line_no,
            ));
        }
        let mut parsed_args = Vec::with_capacity(expected_arity);
        for tok in arg_toks {
            let opnd = parse_operand(tok, line_no)?;
            if let SsaOperand::Var(ref v) = opnd {
                if !defined.contains(v) {
                    return Err(SsaError::new(
                        SsaErrorCode::ESsaUndefVar,
                        format!("undefined register `{v}` in `{op_name}`"),
                        line_no,
                    ));
                }
            }
            parsed_args.push(opnd);
        }
        defined.insert(dst.to_string());
        instrs.push(SsaInstr {
            dst: dst.to_string(),
            op,
            args: parsed_args,
            line_no,
        });
    }

    let ret_operand = ret_operand.ok_or_else(|| {
        SsaError::new(
            SsaErrorCode::ESsaMissingRet,
            "missing `ret <operand>` statement",
            close_line,
        )
    })?;

    Ok(SsaFunction {
        name: fn_name.to_string(),
        params,
        instrs,
        ret_operand,
    })
}

/// Evaluate a parsed `noble-ssa/0` function under exact 64-bit BitVec semantics.
pub fn eval_noble_ssa(func: &SsaFunction, args: &[i64]) -> Result<i64, SsaError> {
    if args.len() != func.params.len() {
        return Err(SsaError::new(
            SsaErrorCode::ESsaParse,
            format!(
                "expected {} i64 arguments for `{}`, got {}",
                func.params.len(),
                func.name,
                args.len()
            ),
            0,
        ));
    }
    let mut env: BTreeMap<&str, i64> = BTreeMap::new();
    for (p, &v) in func.params.iter().zip(args.iter()) {
        env.insert(p.as_str(), v);
    }

    let resolve =
        |env: &BTreeMap<&str, i64>, opnd: &SsaOperand, line_no: usize| -> Result<i64, SsaError> {
            match opnd {
                SsaOperand::Var(name) => env.get(name.as_str()).copied().ok_or_else(|| {
                    SsaError::new(
                        SsaErrorCode::ESsaUndefVar,
                        format!("undefined register `{name}` at runtime"),
                        line_no,
                    )
                }),
                SsaOperand::Imm(imm) => Ok(*imm),
            }
        };

    for ins in &func.instrs {
        let val = match ins.op {
            SsaOp::Add => {
                let a = resolve(&env, &ins.args[0], ins.line_no)?;
                let b = resolve(&env, &ins.args[1], ins.line_no)?;
                a.wrapping_add(b)
            }
            SsaOp::Sub => {
                let a = resolve(&env, &ins.args[0], ins.line_no)?;
                let b = resolve(&env, &ins.args[1], ins.line_no)?;
                a.wrapping_sub(b)
            }
            SsaOp::Mul => {
                let a = resolve(&env, &ins.args[0], ins.line_no)?;
                let b = resolve(&env, &ins.args[1], ins.line_no)?;
                a.wrapping_mul(b)
            }
            SsaOp::And => {
                let a = resolve(&env, &ins.args[0], ins.line_no)?;
                let b = resolve(&env, &ins.args[1], ins.line_no)?;
                a & b
            }
            SsaOp::Or => {
                let a = resolve(&env, &ins.args[0], ins.line_no)?;
                let b = resolve(&env, &ins.args[1], ins.line_no)?;
                a | b
            }
            SsaOp::Xor => {
                let a = resolve(&env, &ins.args[0], ins.line_no)?;
                let b = resolve(&env, &ins.args[1], ins.line_no)?;
                a ^ b
            }
            SsaOp::Shl => {
                let a = resolve(&env, &ins.args[0], ins.line_no)?;
                let b = resolve(&env, &ins.args[1], ins.line_no)?;
                ((a as u64).wrapping_shl((b as u64 & 63) as u32)) as i64
            }
            SsaOp::Lshr => {
                let a = resolve(&env, &ins.args[0], ins.line_no)?;
                let b = resolve(&env, &ins.args[1], ins.line_no)?;
                ((a as u64).wrapping_shr((b as u64 & 63) as u32)) as i64
            }
            SsaOp::Ashr => {
                let a = resolve(&env, &ins.args[0], ins.line_no)?;
                let b = resolve(&env, &ins.args[1], ins.line_no)?;
                a.wrapping_shr((b as u64 & 63) as u32)
            }
            SsaOp::Eq => {
                let a = resolve(&env, &ins.args[0], ins.line_no)?;
                let b = resolve(&env, &ins.args[1], ins.line_no)?;
                i64::from(a == b)
            }
            SsaOp::Lt => {
                let a = resolve(&env, &ins.args[0], ins.line_no)?;
                let b = resolve(&env, &ins.args[1], ins.line_no)?;
                i64::from(a < b)
            }
            SsaOp::Gt => {
                let a = resolve(&env, &ins.args[0], ins.line_no)?;
                let b = resolve(&env, &ins.args[1], ins.line_no)?;
                i64::from(a > b)
            }
            SsaOp::Ult => {
                let a = resolve(&env, &ins.args[0], ins.line_no)?;
                let b = resolve(&env, &ins.args[1], ins.line_no)?;
                i64::from((a as u64) < (b as u64))
            }
            SsaOp::Neg => {
                let a = resolve(&env, &ins.args[0], ins.line_no)?;
                a.wrapping_neg()
            }
            SsaOp::Not => {
                let a = resolve(&env, &ins.args[0], ins.line_no)?;
                !a
            }
            SsaOp::Select => {
                let cond = resolve(&env, &ins.args[0], ins.line_no)?;
                let then_val = resolve(&env, &ins.args[1], ins.line_no)?;
                let else_val = resolve(&env, &ins.args[2], ins.line_no)?;
                if cond != 0 {
                    then_val
                } else {
                    else_val
                }
            }
        };
        env.insert(ins.dst.as_str(), val);
    }

    resolve(&env, &func.ret_operand, 0)
}

// ---------------------------------------------------------------------------
// 6 Disjoint Procedural BitVec-64 Synthesis Families
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct ProceduralTaskSpec {
    family_id: &'static str,
    param_names: Vec<String>,
    spec_text: String,
    reference_ssa: String,
    eval_spec: fn(&[i64], &[i64]) -> i64,
    consts: Vec<i64>,
}

fn eval_rot_xor_blend(args: &[i64], c: &[i64]) -> i64 {
    let (a, b, x) = (args[0], args[1], args[2]);
    let (sh, k0) = (c[0] as u32 & 63, c[1]);
    let rot = ((a as u64).rotate_left(sh)) as i64;
    (rot ^ b.wrapping_mul(k0)).wrapping_sub(x)
}

fn eval_signed_abs_offset(args: &[i64], c: &[i64]) -> i64 {
    let (a, b, x) = (args[0], args[1], args[2]);
    let (k0, mask) = (c[0], c[1]);
    let diff = a.wrapping_sub(b);
    let abs_diff = if diff < 0 { diff.wrapping_neg() } else { diff };
    (abs_diff ^ k0).wrapping_add(x & mask)
}

fn eval_unsigned_min_mix(args: &[i64], c: &[i64]) -> i64 {
    let (a, b, x) = (args[0], args[1], args[2]);
    let (sh, k0) = (c[0] as u32 & 63, c[1]);
    let umin = if (a as u64) < (b as u64) { a } else { b };
    let hi = x.wrapping_shr(sh);
    umin.wrapping_add(hi) ^ (a | k0)
}

fn eval_bit_select_mux(args: &[i64], c: &[i64]) -> i64 {
    let (a, b, x) = (args[0], args[1], args[2]);
    let (mask, k0, k1) = (c[0], c[1], c[2]);
    let cond = (a & mask) == (b & mask);
    let bitmux = (a & x) | ((!a) & b);
    let alt = b.wrapping_sub(x).wrapping_mul(k0);
    if cond {
        bitmux.wrapping_add(k1)
    } else {
        alt ^ a
    }
}

fn eval_quad_chain_fold(args: &[i64], c: &[i64]) -> i64 {
    let (a, b, x, d) = (args[0], args[1], args[2], args[3]);
    let (k0, sh0, sh1) = (c[0], c[1] as u32 & 63, c[2] as u32 & 63);
    let p0 = a.wrapping_add(k0).wrapping_mul(b ^ d);
    let p1 =
        (((x as u64).wrapping_shl(sh0)) as i64).wrapping_sub(((d as u64).wrapping_shr(sh1)) as i64);
    (p0 ^ p1).wrapping_add(!x)
}

fn eval_clamped_sign_mux(args: &[i64], c: &[i64]) -> i64 {
    let (a, b, x, d) = (args[0], args[1], args[2], args[3]);
    let (sh0, k0, k1) = (c[0] as u32 & 63, c[1], c[2]);
    let lhs = a
        .wrapping_sub(x)
        .wrapping_shr(sh0)
        .wrapping_add(d.wrapping_mul(k0));
    let rhs = (b.wrapping_add(d) ^ (!x)).wrapping_sub(k1);
    if a > b {
        lhs
    } else {
        rhs
    }
}

fn build_procedural_task(
    family_id: &'static str,
    fn_name: &str,
    rng: &mut Rng64,
) -> ProceduralTaskSpec {
    match family_id {
        FAMILY_ROT_XOR_BLEND => {
            let sh = rng.range_i64(3, 29);
            let rsh = 64 - sh;
            let k0 = rng.range_i64(5, 97) | 1;
            let spec_text = format!(
                "Compute 64-bit wrapping BitVec result: (((a << {sh}) | (a lshr {rsh})) ^ (b * {k0})) - c"
            );
            let reference_ssa = format!(
                "fn {fn_name}(%a: i64, %b: i64, %c: i64) -> i64 {{\n\
                 \x20 %t0 = i64.shl %a, {sh}\n\
                 \x20 %t1 = i64.lshr %a, {rsh}\n\
                 \x20 %t2 = i64.or %t0, %t1\n\
                 \x20 %t3 = i64.mul %b, {k0}\n\
                 \x20 %t4 = i64.xor %t2, %t3\n\
                 \x20 %out = i64.sub %t4, %c\n\
                 \x20 ret %out\n\
                 }}\n"
            );
            ProceduralTaskSpec {
                family_id,
                param_names: vec!["%a".into(), "%b".into(), "%c".into()],
                spec_text,
                reference_ssa,
                eval_spec: eval_rot_xor_blend,
                consts: vec![sh, k0],
            }
        }
        FAMILY_SIGNED_ABS_OFFSET => {
            let k0 = rng.range_i64(19, 251);
            let mask = (1i64 << rng.range_i64(4, 9)) - 1;
            let spec_text = format!(
                "Compute 64-bit wrapping BitVec result: let diff = a - b; let abs_diff = select(diff < 0, -diff, diff); return (abs_diff ^ {k0}) + (c & {mask})"
            );
            let reference_ssa = format!(
                "fn {fn_name}(%a: i64, %b: i64, %c: i64) -> i64 {{\n\
                 \x20 %diff = i64.sub %a, %b\n\
                 \x20 %is_neg = i64.lt %diff, 0\n\
                 \x20 %neg_d = i64.neg %diff\n\
                 \x20 %abs_d = i64.select %is_neg, %neg_d, %diff\n\
                 \x20 %t0 = i64.xor %abs_d, {k0}\n\
                 \x20 %t1 = i64.and %c, {mask}\n\
                 \x20 %out = i64.add %t0, %t1\n\
                 \x20 ret %out\n\
                 }}\n"
            );
            ProceduralTaskSpec {
                family_id,
                param_names: vec!["%a".into(), "%b".into(), "%c".into()],
                spec_text,
                reference_ssa,
                eval_spec: eval_signed_abs_offset,
                consts: vec![k0, mask],
            }
        }
        FAMILY_UNSIGNED_MIN_MIX => {
            let sh = rng.range_i64(1, 11);
            let k0 = rng.range_i64(11, 199);
            let spec_text = format!(
                "Compute 64-bit wrapping BitVec result: let umin = select(ult(a, b), a, b); return (umin + (c ashr {sh})) ^ (a | {k0})"
            );
            let reference_ssa = format!(
                "fn {fn_name}(%a: i64, %b: i64, %c: i64) -> i64 {{\n\
                 \x20 %cmp = i64.ult %a, %b\n\
                 \x20 %umin = i64.select %cmp, %a, %b\n\
                 \x20 %hi = i64.ashr %c, {sh}\n\
                 \x20 %t0 = i64.add %umin, %hi\n\
                 \x20 %t1 = i64.or %a, {k0}\n\
                 \x20 %out = i64.xor %t0, %t1\n\
                 \x20 ret %out\n\
                 }}\n"
            );
            ProceduralTaskSpec {
                family_id,
                param_names: vec!["%a".into(), "%b".into(), "%c".into()],
                spec_text,
                reference_ssa,
                eval_spec: eval_unsigned_min_mix,
                consts: vec![sh, k0],
            }
        }
        FAMILY_BIT_SELECT_MUX => {
            let mask = (1i64 << rng.range_i64(2, 5)) - 1;
            let k0 = rng.range_i64(3, 47) | 1;
            let k1 = rng.range_i64(13, 173);
            let spec_text = format!(
                "Compute 64-bit wrapping BitVec result: let cond = eq(a & {mask}, b & {mask}); let bitmux = (a & c) | ((~a) & b); let alt = (b - c) * {k0}; return select(cond, bitmux + {k1}, alt ^ a)"
            );
            let reference_ssa = format!(
                "fn {fn_name}(%a: i64, %b: i64, %c: i64) -> i64 {{\n\
                 \x20 %ma = i64.and %a, {mask}\n\
                 \x20 %mb = i64.and %b, {mask}\n\
                 \x20 %cond = i64.eq %ma, %mb\n\
                 \x20 %ac = i64.and %a, %c\n\
                 \x20 %na = i64.not %a\n\
                 \x20 %nab = i64.and %na, %b\n\
                 \x20 %mux = i64.or %ac, %nab\n\
                 \x20 %t_then = i64.add %mux, {k1}\n\
                 \x20 %bc = i64.sub %b, %c\n\
                 \x20 %alt = i64.mul %bc, {k0}\n\
                 \x20 %t_else = i64.xor %alt, %a\n\
                 \x20 %out = i64.select %cond, %t_then, %t_else\n\
                 \x20 ret %out\n\
                 }}\n"
            );
            ProceduralTaskSpec {
                family_id,
                param_names: vec!["%a".into(), "%b".into(), "%c".into()],
                spec_text,
                reference_ssa,
                eval_spec: eval_bit_select_mux,
                consts: vec![mask, k0, k1],
            }
        }
        FAMILY_QUAD_CHAIN_FOLD => {
            let k0 = rng.range_i64(7, 131);
            let sh0 = rng.range_i64(1, 9);
            let sh1 = rng.range_i64(1, 9);
            let spec_text = format!(
                "Compute 64-bit wrapping BitVec result: (((a + {k0}) * (b ^ d)) ^ ((c << {sh0}) - (d lshr {sh1}))) + (~c)"
            );
            let reference_ssa = format!(
                "fn {fn_name}(%a: i64, %b: i64, %c: i64, %d: i64) -> i64 {{\n\
                 \x20 %t0 = i64.add %a, {k0}\n\
                 \x20 %t1 = i64.xor %b, %d\n\
                 \x20 %p0 = i64.mul %t0, %t1\n\
                 \x20 %s0 = i64.shl %c, {sh0}\n\
                 \x20 %s1 = i64.lshr %d, {sh1}\n\
                 \x20 %p1 = i64.sub %s0, %s1\n\
                 \x20 %x0 = i64.xor %p0, %p1\n\
                 \x20 %nc = i64.not %c\n\
                 \x20 %out = i64.add %x0, %nc\n\
                 \x20 ret %out\n\
                 }}\n"
            );
            ProceduralTaskSpec {
                family_id,
                param_names: vec!["%a".into(), "%b".into(), "%c".into(), "%d".into()],
                spec_text,
                reference_ssa,
                eval_spec: eval_quad_chain_fold,
                consts: vec![k0, sh0, sh1],
            }
        }
        _ => {
            // FAMILY_CLAMPED_SIGN_MUX
            let sh0 = rng.range_i64(1, 7);
            let k0 = rng.range_i64(3, 61) | 1;
            let k1 = rng.range_i64(17, 211);
            let spec_text = format!(
                "Compute 64-bit wrapping BitVec result: select(a > b, ((a - c) ashr {sh0}) + (d * {k0}), ((b + d) ^ (~c)) - {k1})"
            );
            let reference_ssa = format!(
                "fn {fn_name}(%a: i64, %b: i64, %c: i64, %d: i64) -> i64 {{\n\
                 \x20 %gt = i64.gt %a, %b\n\
                 \x20 %ac = i64.sub %a, %c\n\
                 \x20 %sh = i64.ashr %ac, {sh0}\n\
                 \x20 %dk = i64.mul %d, {k0}\n\
                 \x20 %lhs = i64.add %sh, %dk\n\
                 \x20 %bd = i64.add %b, %d\n\
                 \x20 %nc = i64.not %c\n\
                 \x20 %bx = i64.xor %bd, %nc\n\
                 \x20 %rhs = i64.sub %bx, {k1}\n\
                 \x20 %out = i64.select %gt, %lhs, %rhs\n\
                 \x20 ret %out\n\
                 }}\n"
            );
            ProceduralTaskSpec {
                family_id: FAMILY_CLAMPED_SIGN_MUX,
                param_names: vec!["%a".into(), "%b".into(), "%c".into(), "%d".into()],
                spec_text,
                reference_ssa,
                eval_spec: eval_clamped_sign_mux,
                consts: vec![sh0, k0, k1],
            }
        }
    }
}

fn generate_task_vectors(
    lockbox_id: &str,
    task_id: &str,
    num_params: usize,
) -> (Vec<Vec<i64>>, Vec<Vec<i64>>) {
    let mut pub_rng = Rng64::from_domain(&format!(
        "{NOBLE_SSA0_SEED_DOMAIN}|{lockbox_id}|{task_id}|public"
    ));
    let mut public_inputs = Vec::with_capacity(PUBLIC_CHECKS_PER_TASK);
    for idx in 0..PUBLIC_CHECKS_PER_TASK {
        let mut row = Vec::with_capacity(num_params);
        for _ in 0..num_params {
            let v = if idx == 0 {
                pub_rng.range_i64(-15, 15)
            } else {
                pub_rng.range_i64(-63, 63)
            };
            row.push(v);
        }
        public_inputs.push(row);
    }

    let mut hid_rng = Rng64::from_domain(&format!(
        "{NOBLE_SSA0_SEED_DOMAIN}|{lockbox_id}|{task_id}|hidden"
    ));
    let edge_vals: [i64; 13] = [
        0,
        1,
        -1,
        2,
        -2,
        63,
        64,
        127,
        -128,
        i64::MAX,
        i64::MIN,
        0x5555_5555_5555_5555_i64,
        0xAAAA_AAAA_AAAA_AAAA_u64 as i64,
    ];
    let mut hidden_inputs = Vec::with_capacity(HIDDEN_VECTORS_PER_TASK);
    for i in 0..HIDDEN_VECTORS_PER_TASK {
        if i < edge_vals.len() {
            let mut row = Vec::with_capacity(num_params);
            for j in 0..num_params {
                row.push(edge_vals[(i + j * 3) % edge_vals.len()]);
            }
            hidden_inputs.push(row);
        } else {
            let mut row = Vec::with_capacity(num_params);
            for _ in 0..num_params {
                row.push(hid_rng.next_i64());
            }
            hidden_inputs.push(row);
        }
    }
    (public_inputs, hidden_inputs)
}

// ---------------------------------------------------------------------------
// Manifest, Sealed Contract, Submission & Graded Bundle Data Structures
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicCheck {
    pub inputs: Vec<i64>,
    pub output: i64,
}

impl PublicCheck {
    fn to_json(&self) -> JsonValue {
        let mut m = BTreeMap::new();
        m.insert(
            "inputs".into(),
            JsonValue::Array(self.inputs.iter().map(|&v| JsonValue::Int(v)).collect()),
        );
        m.insert("output".into(), JsonValue::Int(self.output));
        JsonValue::Object(m)
    }

    fn from_json(val: &JsonValue) -> Result<Self, String> {
        let arr = val
            .req_field("inputs")?
            .as_array()
            .ok_or("public check `inputs` must be an array")?;
        let mut inputs = Vec::with_capacity(arr.len());
        for item in arr {
            inputs.push(
                item.as_i64()
                    .ok_or("public check input element must be i64")?,
            );
        }
        let output = val
            .req_field("output")?
            .as_i64()
            .ok_or("public check `output` must be i64")?;
        Ok(Self { inputs, output })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NobleSsa0Manifest {
    pub lockbox_id: String,
    pub population_id: String,
    pub seed_domain: String,
    pub master_seed: u64,
    pub cohort_count: usize,
    pub episodes_per_cohort: usize,
    pub total_episodes: usize,
    pub public_checks_per_task: usize,
    pub hidden_vectors_per_task: usize,
    pub total_hidden_tests: usize,
    pub cohort_seeds: Vec<u64>,
    pub public_tasks_sha256: String,
    pub sealed_contracts_sha256: String,
}

impl NobleSsa0Manifest {
    pub fn to_json(&self) -> JsonValue {
        let mut m = BTreeMap::new();
        m.insert(
            "schema_version".into(),
            JsonValue::String(NOBLE_SSA0_MANIFEST_SCHEMA.into()),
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
        m.insert("master_seed".into(), JsonValue::Uint(self.master_seed));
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
            "cohort_seeds".into(),
            JsonValue::Array(
                self.cohort_seeds
                    .iter()
                    .map(|&s| JsonValue::Uint(s))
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

    pub fn from_bytes(raw: &[u8], limits: ParseLimits) -> Result<Self, String> {
        let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
        let schema = req_str(&val, "schema_version")?;
        if schema != NOBLE_SSA0_MANIFEST_SCHEMA {
            return Err(format!("unsupported noble-ssa0 manifest schema `{schema}`"));
        }
        let seed_domain = req_str(&val, "seed_domain")?;
        if seed_domain != NOBLE_SSA0_SEED_DOMAIN {
            return Err(format!(
                "unexpected seed_domain `{seed_domain}` (expected `{NOBLE_SSA0_SEED_DOMAIN}`)"
            ));
        }
        let cohort_seeds_arr = val
            .req_field("cohort_seeds")?
            .as_array()
            .ok_or("manifest `cohort_seeds` must be an array")?;
        let mut cohort_seeds = Vec::with_capacity(cohort_seeds_arr.len());
        for s in cohort_seeds_arr {
            cohort_seeds.push(s.as_u64().ok_or("cohort seed must be u64")?);
        }
        Ok(Self {
            lockbox_id: req_str(&val, "lockbox_id")?,
            population_id: req_str(&val, "population_id")?,
            seed_domain,
            master_seed: req_u64(&val, "master_seed")?,
            cohort_count: req_usize(&val, "cohort_count")?,
            episodes_per_cohort: req_usize(&val, "episodes_per_cohort")?,
            total_episodes: req_usize(&val, "total_episodes")?,
            public_checks_per_task: req_usize(&val, "public_checks_per_task")?,
            hidden_vectors_per_task: req_usize(&val, "hidden_vectors_per_task")?,
            total_hidden_tests: req_usize(&val, "total_hidden_tests")?,
            cohort_seeds,
            public_tasks_sha256: req_str(&val, "public_tasks_sha256")?,
            sealed_contracts_sha256: req_str(&val, "sealed_contracts_sha256")?,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealedNobleSsa0Contract {
    pub task_id: String,
    pub cohort_index: usize,
    pub episode_index: usize,
    pub family_id: String,
    pub num_params: usize,
    pub public_checks: Vec<PublicCheck>,
    pub hidden_vectors: Vec<Vec<i64>>,
    pub hidden_expected_outputs: Vec<i64>,
    pub reference_ssa_sha256: String,
}

impl SealedNobleSsa0Contract {
    fn to_json(&self) -> JsonValue {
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
        m.insert(
            "family_id".into(),
            JsonValue::String(self.family_id.clone()),
        );
        m.insert("num_params".into(), JsonValue::Uint(self.num_params as u64));
        m.insert(
            "public_checks".into(),
            JsonValue::Array(
                self.public_checks
                    .iter()
                    .map(PublicCheck::to_json)
                    .collect(),
            ),
        );
        m.insert(
            "hidden_vectors".into(),
            JsonValue::Array(
                self.hidden_vectors
                    .iter()
                    .map(|row| JsonValue::Array(row.iter().map(|&v| JsonValue::Int(v)).collect()))
                    .collect(),
            ),
        );
        m.insert(
            "hidden_expected_outputs".into(),
            JsonValue::Array(
                self.hidden_expected_outputs
                    .iter()
                    .map(|&v| JsonValue::Int(v))
                    .collect(),
            ),
        );
        m.insert(
            "reference_ssa_sha256".into(),
            JsonValue::String(self.reference_ssa_sha256.clone()),
        );
        JsonValue::Object(m)
    }

    fn from_json(val: &JsonValue) -> Result<Self, String> {
        let pub_arr = val
            .req_field("public_checks")?
            .as_array()
            .ok_or("sealed contract `public_checks` must be array")?;
        let mut public_checks = Vec::with_capacity(pub_arr.len());
        for item in pub_arr {
            public_checks.push(PublicCheck::from_json(item)?);
        }
        let hid_arr = val
            .req_field("hidden_vectors")?
            .as_array()
            .ok_or("sealed contract `hidden_vectors` must be array")?;
        let mut hidden_vectors = Vec::with_capacity(hid_arr.len());
        for row_val in hid_arr {
            let row_arr = row_val
                .as_array()
                .ok_or("hidden vector row must be array")?;
            let mut row = Vec::with_capacity(row_arr.len());
            for elem in row_arr {
                row.push(elem.as_i64().ok_or("hidden vector element must be i64")?);
            }
            hidden_vectors.push(row);
        }
        let exp_arr = val
            .req_field("hidden_expected_outputs")?
            .as_array()
            .ok_or("sealed contract `hidden_expected_outputs` must be array")?;
        let mut hidden_expected_outputs = Vec::with_capacity(exp_arr.len());
        for elem in exp_arr {
            hidden_expected_outputs
                .push(elem.as_i64().ok_or("hidden expected output must be i64")?);
        }
        let num_params = req_usize(val, "num_params")?;
        if hidden_vectors.len() != hidden_expected_outputs.len() {
            return Err("hidden_vectors length mismatches hidden_expected_outputs".into());
        }
        if hidden_vectors.iter().any(|r| r.len() != num_params) {
            return Err("hidden vector arity mismatches num_params".into());
        }
        Ok(Self {
            task_id: req_str(val, "task_id")?,
            cohort_index: req_usize(val, "cohort_index")?,
            episode_index: req_usize(val, "episode_index")?,
            family_id: req_str(val, "family_id")?,
            num_params,
            public_checks,
            hidden_vectors,
            hidden_expected_outputs,
            reference_ssa_sha256: req_str(val, "reference_ssa_sha256")?,
        })
    }
}

#[derive(Clone, Debug)]
pub struct GeneratedNobleSsa0Lockbox {
    pub manifest: NobleSsa0Manifest,
    pub public_tasks_json: JsonValue,
    pub sealed_contracts_json: JsonValue,
    pub initial_ledger: LockboxLedger,
    /// In-memory reference programs strictly for self-check & Rust tests (NEVER exported publicly).
    pub reference_ssa_by_task: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubmittedSsa0Response {
    pub task_id: String,
    pub ssa_source: String,
    /// Producer claim: NEVER trusted; used solely to detect forged claims.
    pub claimed_pass: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubmittedSsa0Arm {
    pub arm_id: String,
    pub responses: Vec<SubmittedSsa0Response>,
}

/// Optional additive extra arm (e.g. a matched-budget frozen-`G0` fork) graded in the
/// same single-use lockbox pass as the candidate/root arms. Carries its own
/// `model_sha256` custody pin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NobleSsa0ExtraArmSubmission {
    pub arm_id: String,
    pub model_sha256: String,
    pub responses: Vec<SubmittedSsa0Response>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NobleSsa0Submission {
    pub lockbox_id: String,
    pub attempt_id: String,
    pub model_label: String,
    pub candidate_arm_id: String,
    pub candidate_sha256: String,
    pub root_arm_id: String,
    pub root_sha256: String,
    pub arms: Vec<SubmittedSsa0Arm>,
    /// Additive optional field (`extra_arms` in JSON; omitted/empty for legacy 2-arm
    /// submissions, which grade identically).
    pub extra_arms: Vec<NobleSsa0ExtraArmSubmission>,
}

#[derive(Clone, Debug)]
pub struct GradedNobleSsa0Bundle {
    pub aggregate_verdict_json: JsonValue,
    pub receipt_json: JsonValue,
    pub updated_ledger: LockboxLedger,
    pub summary_markdown: String,
}

// ---------------------------------------------------------------------------
// Generation, Zero-Leak Verification, Export Receipt & Parsing
// ---------------------------------------------------------------------------

pub fn generate_noble_ssa0_lockbox(lockbox_id: &str) -> Result<GeneratedNobleSsa0Lockbox, String> {
    if !valid_lockbox_id(lockbox_id) {
        return Err(format!("invalid lockbox_id `{lockbox_id}`"));
    }
    // Verify 100% disjointness against known rsi-lab DEV & EVAL family names.
    for fam in ALL_LOCKBOX_FAMILIES {
        if RSI_LAB_DISJOINT_DEV_EVAL_FAMILIES.contains(&fam) {
            return Err(format!("lockbox family `{fam}` overlaps rsi-lab DEV/EVAL"));
        }
    }

    let master_tag = format!("{NOBLE_SSA0_SEED_DOMAIN}|{lockbox_id}|master");
    let master_seed = seed_u64_from_tag(&master_tag);
    let mut cohort_seeds = Vec::with_capacity(COHORT_COUNT);
    let mut public_task_nodes = Vec::with_capacity(TOTAL_EPISODES);
    let mut sealed_contract_nodes = Vec::with_capacity(TOTAL_EPISODES);
    let mut reference_ssa_by_task = BTreeMap::new();

    for cohort_idx in 0..COHORT_COUNT {
        let cohort_tag = format!("{NOBLE_SSA0_SEED_DOMAIN}|{lockbox_id}|cohort|{cohort_idx}");
        let cohort_seed = seed_u64_from_tag(&cohort_tag);
        cohort_seeds.push(cohort_seed);
        let mut cohort_rng = Rng64::from_domain(&cohort_tag);

        let mut families = ALL_LOCKBOX_FAMILIES;
        cohort_rng.shuffle(&mut families);

        for (ep_idx, &family_id) in families.iter().enumerate() {
            let task_id = format!("noble_ssa0_v1_c{cohort_idx}_e{ep_idx:02}");
            let fn_name = format!("lockbox_fn_c{cohort_idx}_e{ep_idx:02}");
            let spec = build_procedural_task(family_id, &fn_name, &mut cohort_rng);
            let num_params = spec.param_names.len();
            let (pub_inputs, hid_inputs) = generate_task_vectors(lockbox_id, &task_id, num_params);

            // Independently self-check that the reference SSA compiles and agrees on 100% of vectors.
            let ref_fn = parse_noble_ssa(&spec.reference_ssa).map_err(|e| {
                format!(
                    "internal generator error parsing reference SSA for `{task_id}`: {}",
                    e.detail
                )
            })?;
            if ref_fn.params.len() != num_params {
                return Err(format!(
                    "internal reference param arity mismatch for `{task_id}`"
                ));
            }

            let mut public_checks = Vec::with_capacity(PUBLIC_CHECKS_PER_TASK);
            for inp in &pub_inputs {
                let expected_out = (spec.eval_spec)(inp, &spec.consts);
                let ref_out = eval_noble_ssa(&ref_fn, inp).map_err(|e| {
                    format!(
                        "internal reference eval error for `{task_id}`: {}",
                        e.detail
                    )
                })?;
                if ref_out != expected_out {
                    return Err(format!(
                        "internal reference/spec mismatch on public check for `{task_id}`: {ref_out} != {expected_out}"
                    ));
                }
                public_checks.push(PublicCheck {
                    inputs: inp.clone(),
                    output: expected_out,
                });
            }

            let mut hidden_expected_outputs = Vec::with_capacity(HIDDEN_VECTORS_PER_TASK);
            for inp in &hid_inputs {
                let expected_out = (spec.eval_spec)(inp, &spec.consts);
                let ref_out = eval_noble_ssa(&ref_fn, inp).map_err(|e| {
                    format!(
                        "internal reference eval error for `{task_id}`: {}",
                        e.detail
                    )
                })?;
                if ref_out != expected_out {
                    return Err(format!(
                        "internal reference/spec mismatch on hidden check for `{task_id}`: {ref_out} != {expected_out}"
                    ));
                }
                hidden_expected_outputs.push(expected_out);
            }

            let ref_sha = sha256_hex(spec.reference_ssa.as_bytes());
            reference_ssa_by_task.insert(task_id.clone(), spec.reference_ssa);

            // Strictly stripped public task: expected == {}, hidden_vectors == [], zero reference code!
            let mut pub_obj = BTreeMap::new();
            pub_obj.insert("task_id".into(), JsonValue::String(task_id.clone()));
            pub_obj.insert("cohort_index".into(), JsonValue::Uint(cohort_idx as u64));
            pub_obj.insert("episode_index".into(), JsonValue::Uint(ep_idx as u64));
            pub_obj.insert("fn_name".into(), JsonValue::String(fn_name));
            pub_obj.insert(
                "param_names".into(),
                JsonValue::Array(
                    spec.param_names
                        .iter()
                        .map(|p| JsonValue::String(p.clone()))
                        .collect(),
                ),
            );
            pub_obj.insert("spec_text".into(), JsonValue::String(spec.spec_text));
            pub_obj.insert(
                "public_checks".into(),
                JsonValue::Array(public_checks.iter().map(PublicCheck::to_json).collect()),
            );
            pub_obj.insert("expected".into(), JsonValue::Object(BTreeMap::new()));
            pub_obj.insert("hidden_vectors".into(), JsonValue::Array(Vec::new()));
            public_task_nodes.push(JsonValue::Object(pub_obj));

            let contract = SealedNobleSsa0Contract {
                task_id,
                cohort_index: cohort_idx,
                episode_index: ep_idx,
                family_id: spec.family_id.to_string(),
                num_params,
                public_checks,
                hidden_vectors: hid_inputs,
                hidden_expected_outputs,
                reference_ssa_sha256: ref_sha,
            };
            sealed_contract_nodes.push(contract.to_json());
        }
    }

    let mut public_root = BTreeMap::new();
    public_root.insert(
        "schema_version".into(),
        JsonValue::String(NOBLE_SSA0_PUBLIC_SCHEMA.into()),
    );
    public_root.insert("lockbox_id".into(), JsonValue::String(lockbox_id.into()));
    public_root.insert("population_id".into(), JsonValue::String(lockbox_id.into()));
    public_root.insert(
        "seed_domain".into(),
        JsonValue::String(NOBLE_SSA0_SEED_DOMAIN.into()),
    );
    public_root.insert("cohort_count".into(), JsonValue::Uint(COHORT_COUNT as u64));
    public_root.insert(
        "episodes_per_cohort".into(),
        JsonValue::Uint(EPISODES_PER_COHORT as u64),
    );
    public_root.insert(
        "total_episodes".into(),
        JsonValue::Uint(TOTAL_EPISODES as u64),
    );
    public_root.insert("tasks".into(), JsonValue::Array(public_task_nodes));
    let public_tasks_json = JsonValue::Object(public_root);

    let mut sealed_root = BTreeMap::new();
    sealed_root.insert(
        "schema_version".into(),
        JsonValue::String(NOBLE_SSA0_SEALED_SCHEMA.into()),
    );
    sealed_root.insert("lockbox_id".into(), JsonValue::String(lockbox_id.into()));
    sealed_root.insert("population_id".into(), JsonValue::String(lockbox_id.into()));
    sealed_root.insert(
        "seed_domain".into(),
        JsonValue::String(NOBLE_SSA0_SEED_DOMAIN.into()),
    );
    sealed_root.insert("contracts".into(), JsonValue::Array(sealed_contract_nodes));
    let sealed_contracts_json = JsonValue::Object(sealed_root);

    let public_tasks_sha256 = sha256_hex(to_pretty_string(&public_tasks_json).as_bytes());
    let sealed_contracts_sha256 = sha256_hex(to_pretty_string(&sealed_contracts_json).as_bytes());

    let manifest = NobleSsa0Manifest {
        lockbox_id: lockbox_id.into(),
        population_id: lockbox_id.into(),
        seed_domain: NOBLE_SSA0_SEED_DOMAIN.into(),
        master_seed,
        cohort_count: COHORT_COUNT,
        episodes_per_cohort: EPISODES_PER_COHORT,
        total_episodes: TOTAL_EPISODES,
        public_checks_per_task: PUBLIC_CHECKS_PER_TASK,
        hidden_vectors_per_task: HIDDEN_VECTORS_PER_TASK,
        total_hidden_tests: TOTAL_HIDDEN_TESTS,
        cohort_seeds,
        public_tasks_sha256,
        sealed_contracts_sha256,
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

    Ok(GeneratedNobleSsa0Lockbox {
        manifest,
        public_tasks_json,
        sealed_contracts_json,
        initial_ledger,
        reference_ssa_by_task,
    })
}

/// Fail-closed zero-leak verifier for exported `public_tasks.json`.
///
/// Enforces:
/// - `expected == {}` on every task,
/// - `hidden_vectors == []` on every task,
/// - zero forbidden answer / reference / family keys anywhere in any task object,
/// - zero reference `noble-ssa/0` syntax leaked in `spec_text`,
/// - exact SHA-256 and metadata match against `manifest` when supplied.
pub fn verify_noble_ssa0_public_zero_leak(
    raw: &[u8],
    manifest: Option<&NobleSsa0Manifest>,
    limits: ParseLimits,
) -> Result<(), String> {
    if let Some(m) = manifest {
        let actual_sha = sha256_hex(raw);
        if actual_sha != m.public_tasks_sha256 {
            return Err(format!(
                "public_tasks.json sha256 mismatch: `{actual_sha}` != `{}`",
                m.public_tasks_sha256
            ));
        }
    }
    let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
    let schema = req_str(&val, "schema_version")?;
    if schema != NOBLE_SSA0_PUBLIC_SCHEMA {
        return Err(format!("unsupported public_tasks schema `{schema}`"));
    }
    let seed_domain = req_str(&val, "seed_domain")?;
    if seed_domain != NOBLE_SSA0_SEED_DOMAIN {
        return Err(format!(
            "unexpected seed_domain `{seed_domain}` in public_tasks.json"
        ));
    }
    if let Some(m) = manifest {
        if req_str(&val, "lockbox_id")? != m.lockbox_id {
            return Err("public_tasks lockbox_id mismatches manifest".into());
        }
    }
    let tasks = val
        .req_field("tasks")?
        .as_array()
        .ok_or("public_tasks `tasks` must be an array")?;
    if tasks.len() != TOTAL_EPISODES {
        return Err(format!(
            "expected {TOTAL_EPISODES} public tasks, got {}",
            tasks.len()
        ));
    }
    const FORBIDDEN_KEYS: [&str; 10] = [
        "reference_ssa",
        "reference_code",
        "reference_source",
        "solution",
        "hidden_outputs",
        "hidden_expected_outputs",
        "sealed_answers",
        "family",
        "family_id",
        "family_name",
    ];
    let mut seen_ids = BTreeSet::new();
    for task in tasks {
        let obj = task
            .as_object()
            .ok_or("public task entry must be a JSON object")?;
        for forbidden in FORBIDDEN_KEYS {
            if obj.contains_key(forbidden) {
                return Err(format!(
                    "zero-leak violation: forbidden key `{forbidden}` present in public task"
                ));
            }
        }
        let task_id = req_str(task, "task_id")?;
        if !seen_ids.insert(task_id.clone()) {
            return Err(format!(
                "duplicate task_id `{task_id}` in public_tasks.json"
            ));
        }
        let expected_obj = task
            .req_field("expected")?
            .as_object()
            .ok_or("public task `expected` must be an empty JSON object `{}`")?;
        if !expected_obj.is_empty() {
            return Err(format!(
                "zero-leak violation: task `{task_id}` has non-empty `expected` object"
            ));
        }
        let hidden_arr = task
            .req_field("hidden_vectors")?
            .as_array()
            .ok_or("public task `hidden_vectors` must be an empty JSON array `[]`")?;
        if !hidden_arr.is_empty() {
            return Err(format!(
                "zero-leak violation: task `{task_id}` has non-empty `hidden_vectors` array"
            ));
        }
        let spec_text = req_str(task, "spec_text")?;
        if spec_text.contains("i64.") || spec_text.contains("ret %") || spec_text.contains("fn ") {
            return Err(format!(
                "zero-leak violation: task `{task_id}` spec_text contains reference SSA syntax"
            ));
        }
        let pub_checks = task
            .req_field("public_checks")?
            .as_array()
            .ok_or("public task `public_checks` must be an array")?;
        if pub_checks.len() != PUBLIC_CHECKS_PER_TASK {
            return Err(format!(
                "task `{task_id}` expected {PUBLIC_CHECKS_PER_TASK} public_checks, got {}",
                pub_checks.len()
            ));
        }
    }
    Ok(())
}

pub fn build_noble_ssa0_export_receipt(manifest: &NobleSsa0Manifest) -> JsonValue {
    let mut m = BTreeMap::new();
    m.insert(
        "schema_version".into(),
        JsonValue::String(NOBLE_SSA0_EXPORT_RECEIPT_SCHEMA.into()),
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
        "seed_domain".into(),
        JsonValue::String(manifest.seed_domain.clone()),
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
    m.insert("hidden_vectors_stripped".into(), JsonValue::Bool(true));
    m.insert("reference_code_leaked".into(), JsonValue::Bool(false));
    JsonValue::Object(m)
}

pub fn parse_noble_ssa0_sealed_contracts(
    raw: &[u8],
    limits: ParseLimits,
) -> Result<Vec<SealedNobleSsa0Contract>, String> {
    let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
    let schema = req_str(&val, "schema_version")?;
    if schema != NOBLE_SSA0_SEALED_SCHEMA {
        return Err(format!("unsupported sealed contracts schema `{schema}`"));
    }
    let seed_domain = req_str(&val, "seed_domain")?;
    if seed_domain != NOBLE_SSA0_SEED_DOMAIN {
        return Err(format!(
            "unexpected seed_domain `{seed_domain}` in sealed_contracts.json"
        ));
    }
    let arr = val
        .req_field("contracts")?
        .as_array()
        .ok_or("sealed_contracts `contracts` must be an array")?;
    if arr.len() != TOTAL_EPISODES {
        return Err(format!(
            "expected {TOTAL_EPISODES} sealed contracts, got {}",
            arr.len()
        ));
    }
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let c = SealedNobleSsa0Contract::from_json(item)?;
        if c.hidden_vectors.len() != HIDDEN_VECTORS_PER_TASK {
            return Err(format!(
                "sealed contract `{}` expected {HIDDEN_VECTORS_PER_TASK} hidden vectors, got {}",
                c.task_id,
                c.hidden_vectors.len()
            ));
        }
        out.push(c);
    }
    Ok(out)
}

pub fn parse_noble_ssa0_submission(
    raw: &[u8],
    limits: ParseLimits,
) -> Result<NobleSsa0Submission, String> {
    let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
    let schema = req_str(&val, "schema_version")?;
    if schema != NOBLE_SSA0_SUBMISSION_SCHEMA {
        return Err(format!("unsupported submission schema `{schema}`"));
    }
    let lockbox_id = req_str(&val, "lockbox_id")?;
    let attempt_id = req_str(&val, "attempt_id")?;
    if attempt_id.trim().is_empty() {
        return Err("submission `attempt_id` must be non-empty".into());
    }
    let model_label = req_str(&val, "model_label")?;
    let candidate_arm_id = req_str(&val, "candidate_arm_id")?;
    let candidate_sha256 = req_str(&val, "candidate_sha256")?;
    let root_arm_id = req_str(&val, "root_arm_id")?;
    let root_sha256 = req_str(&val, "root_sha256")?;
    if !is_hex64(&candidate_sha256) {
        return Err("submission `candidate_sha256` must be 64 lowercase hex chars".into());
    }
    if !is_hex64(&root_sha256) {
        return Err("submission `root_sha256` must be 64 lowercase hex chars".into());
    }

    let arms_arr = val
        .req_field("arms")?
        .as_array()
        .ok_or("submission `arms` must be an array")?;
    if arms_arr.is_empty() {
        return Err("submission `arms` must contain at least one arm".into());
    }
    let mut arms = Vec::with_capacity(arms_arr.len());
    let mut seen_arm_ids = BTreeSet::new();
    for arm_val in arms_arr {
        let arm_id = req_str(arm_val, "arm_id")?;
        if !seen_arm_ids.insert(arm_id.clone()) {
            return Err(format!("duplicate arm_id `{arm_id}` in submission"));
        }
        let responses = parse_ssa0_responses(arm_val)?;
        arms.push(SubmittedSsa0Arm { arm_id, responses });
    }

    let mut extra_arms = Vec::new();
    if let Some(extra_val) = val.as_object().and_then(|o| o.get("extra_arms")) {
        let extra_arr = extra_val
            .as_array()
            .ok_or("submission `extra_arms` must be an array")?;
        for arm_val in extra_arr {
            let arm_id = req_str(arm_val, "arm_id")?;
            if !seen_arm_ids.insert(arm_id.clone()) {
                return Err(format!("duplicate arm_id `{arm_id}` in submission"));
            }
            let model_sha256 = req_str(arm_val, "model_sha256")?;
            if !is_hex64(&model_sha256) {
                return Err(format!(
                    "extra arm `{arm_id}` `model_sha256` must be 64 lowercase hex chars"
                ));
            }
            let responses = parse_ssa0_responses(arm_val)?;
            extra_arms.push(NobleSsa0ExtraArmSubmission {
                arm_id,
                model_sha256,
                responses,
            });
        }
    }

    Ok(NobleSsa0Submission {
        lockbox_id,
        attempt_id,
        model_label,
        candidate_arm_id,
        candidate_sha256,
        root_arm_id,
        root_sha256,
        arms,
        extra_arms,
    })
}

fn parse_ssa0_responses(arm_val: &JsonValue) -> Result<Vec<SubmittedSsa0Response>, String> {
    let resp_arr = arm_val
        .req_field("responses")?
        .as_array()
        .ok_or("arm `responses` must be an array")?;
    let mut responses = Vec::with_capacity(resp_arr.len());
    for r in resp_arr {
        let task_id = req_str(r, "task_id")?;
        let ssa_source = req_str(r, "ssa_source")?;
        let claimed_pass = r
            .as_object()
            .and_then(|o| o.get("claimed_pass"))
            .and_then(JsonValue::as_bool)
            .unwrap_or(false);
        responses.push(SubmittedSsa0Response {
            task_id,
            ssa_source,
            claimed_pass,
        });
    }
    Ok(responses)
}

// ---------------------------------------------------------------------------
// Independent Aggregate-Only Grading & Single-Use Consumption
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SingleEvalOutcome {
    passed: bool,
    err_code: SsaErrorCode,
    hidden_passed_count: usize,
}

fn grade_single_ssa0_response(
    ssa_source: &str,
    contract: &SealedNobleSsa0Contract,
) -> SingleEvalOutcome {
    let func = match parse_noble_ssa(ssa_source) {
        Ok(f) => f,
        Err(err) => {
            return SingleEvalOutcome {
                passed: false,
                err_code: err.code,
                hidden_passed_count: 0,
            };
        }
    };
    if func.params.len() != contract.num_params {
        return SingleEvalOutcome {
            passed: false,
            err_code: SsaErrorCode::ESsaParse,
            hidden_passed_count: 0,
        };
    }

    // Phase 1: check public checks
    for check in &contract.public_checks {
        match eval_noble_ssa(&func, &check.inputs) {
            Ok(actual) if actual == check.output => {}
            Ok(_) => {
                return SingleEvalOutcome {
                    passed: false,
                    err_code: SsaErrorCode::ESsaPublicFail,
                    hidden_passed_count: 0,
                };
            }
            Err(err) => {
                return SingleEvalOutcome {
                    passed: false,
                    err_code: err.code,
                    hidden_passed_count: 0,
                };
            }
        }
    }

    // Phase 2: check all 128 hidden BV64 spec vectors
    let mut hid_pass = 0usize;
    for (vec_in, &expected_out) in contract
        .hidden_vectors
        .iter()
        .zip(contract.hidden_expected_outputs.iter())
    {
        match eval_noble_ssa(&func, vec_in) {
            Ok(actual) if actual == expected_out => hid_pass += 1,
            Ok(_) => {}
            Err(err) => {
                return SingleEvalOutcome {
                    passed: false,
                    err_code: err.code,
                    hidden_passed_count: hid_pass,
                };
            }
        }
    }

    if hid_pass == contract.hidden_vectors.len() {
        SingleEvalOutcome {
            passed: true,
            err_code: SsaErrorCode::ENone,
            hidden_passed_count: hid_pass,
        }
    } else {
        SingleEvalOutcome {
            passed: false,
            err_code: SsaErrorCode::ESsaHiddenFail,
            hidden_passed_count: hid_pass,
        }
    }
}

struct GradedArmInternal {
    arm_id: String,
    passed_by_idx: Vec<bool>,
    passed_episodes: usize,
    failed_episodes: usize,
    public_only_overfit_episodes: usize,
    forged_claims: usize,
    hidden_vectors_passed_total: usize,
    error_code_counts: BTreeMap<String, usize>,
}

impl GradedArmInternal {
    fn to_aggregate_json(&self) -> JsonValue {
        let mut err_map = BTreeMap::new();
        for code in SsaErrorCode::all() {
            let key = code.as_str().to_string();
            let count = self.error_code_counts.get(&key).copied().unwrap_or(0);
            err_map.insert(key, JsonValue::Uint(count as u64));
        }
        let mut m = BTreeMap::new();
        m.insert("arm_id".into(), JsonValue::String(self.arm_id.clone()));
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
            "hidden_vectors_passed_total".into(),
            JsonValue::Uint(self.hidden_vectors_passed_total as u64),
        );
        m.insert(
            "hidden_vectors_total".into(),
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
    contracts: &[SealedNobleSsa0Contract],
    manifest: &NobleSsa0Manifest,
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

pub fn grade_noble_ssa0_submission(
    manifest: &NobleSsa0Manifest,
    contracts: &[SealedNobleSsa0Contract],
    submission: &NobleSsa0Submission,
    submission_sha256: &str,
    ledger: &LockboxLedger,
    consumed_at: &str,
) -> Result<GradedNobleSsa0Bundle, String> {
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

    let contract_idx_by_id: BTreeMap<&str, usize> = contracts
        .iter()
        .enumerate()
        .map(|(i, c)| (c.task_id.as_str(), i))
        .collect();

    let mut graded_arms: BTreeMap<String, GradedArmInternal> = BTreeMap::new();
    let mut total_forged_claims_all_arms = 0usize;

    let mut seen_ids: BTreeSet<&str> = BTreeSet::new();
    let all_arms = submission
        .arms
        .iter()
        .map(|a| (a.arm_id.as_str(), a.responses.as_slice()))
        .chain(
            submission
                .extra_arms
                .iter()
                .map(|a| (a.arm_id.as_str(), a.responses.as_slice())),
        );
    for (arm_id, arm_responses) in all_arms {
        if !seen_ids.insert(arm_id) {
            return Err(format!("duplicate arm_id `{arm_id}` in submission"));
        }
        if arm_responses.len() != contracts.len() {
            return Err(format!(
                "arm `{}` submitted {} responses, expected {}",
                arm_id,
                arm_responses.len(),
                contracts.len()
            ));
        }
        let mut seen = vec![false; contracts.len()];
        let mut passed_by_idx = vec![false; contracts.len()];
        let mut passed_episodes = 0usize;
        let mut failed_episodes = 0usize;
        let mut public_only_overfit_episodes = 0usize;
        let mut forged_claims = 0usize;
        let mut hidden_vectors_passed_total = 0usize;
        let mut error_code_counts: BTreeMap<String, usize> = BTreeMap::new();

        for resp in arm_responses {
            let Some(&idx) = contract_idx_by_id.get(resp.task_id.as_str()) else {
                return Err(format!(
                    "arm `{}` contains unknown task_id `{}`",
                    arm_id, resp.task_id
                ));
            };
            if seen[idx] {
                return Err(format!(
                    "arm `{}` contains duplicate response for task_id `{}`",
                    arm_id, resp.task_id
                ));
            }
            seen[idx] = true;

            let outcome = grade_single_ssa0_response(&resp.ssa_source, &contracts[idx]);
            passed_by_idx[idx] = outcome.passed;
            hidden_vectors_passed_total += outcome.hidden_passed_count;
            *error_code_counts
                .entry(outcome.err_code.as_str().to_string())
                .or_insert(0) += 1;
            if outcome.passed {
                passed_episodes += 1;
            } else {
                failed_episodes += 1;
                if outcome.err_code == SsaErrorCode::ESsaHiddenFail {
                    public_only_overfit_episodes += 1;
                }
                if resp.claimed_pass {
                    forged_claims += 1;
                }
            }
        }

        total_forged_claims_all_arms += forged_claims;
        graded_arms.insert(
            arm_id.to_string(),
            GradedArmInternal {
                arm_id: arm_id.to_string(),
                passed_by_idx,
                passed_episodes,
                failed_episodes,
                public_only_overfit_episodes,
                forged_claims,
                hidden_vectors_passed_total,
                error_code_counts,
            },
        );
    }

    let cand_arm = graded_arms
        .get(&submission.candidate_arm_id)
        .ok_or_else(|| {
            format!(
                "candidate_arm_id `{}` not found in submission arms",
                submission.candidate_arm_id
            )
        })?;
    let root_arm = graded_arms.get(&submission.root_arm_id).ok_or_else(|| {
        format!(
            "root_arm_id `{}` not found in submission arms",
            submission.root_arm_id
        )
    })?;

    let cand_vs_root =
        paired_between_arms("candidate_vs_root", cand_arm, root_arm, contracts, manifest);

    let extra_ids: BTreeSet<&str> = submission
        .extra_arms
        .iter()
        .map(|a| a.arm_id.as_str())
        .collect();
    let mut control_comparisons = Vec::new();
    let mut placebo_beaten = true;
    for (arm_id, ctrl_arm) in &graded_arms {
        if arm_id == &submission.candidate_arm_id
            || arm_id == &submission.root_arm_id
            || extra_ids.contains(arm_id.as_str())
        {
            continue;
        }
        let cmp = paired_between_arms(
            &format!("candidate_vs_{arm_id}"),
            cand_arm,
            ctrl_arm,
            contracts,
            manifest,
        );
        if arm_id.to_ascii_lowercase().contains("placebo") && cmp.net_gains <= 0 {
            placebo_beaten = false;
        }
        control_comparisons.push(cmp);
    }

    // Extra arms (additive `extra_arms`): aggregate-only candidate-vs-arm 2x2 counts + exact
    // one-sided McNemar p-value (same helper as `control_comparisons`). Placebo-named extra
    // arms must also be beaten, exactly like legacy placebo control arms.
    let mut extra_arm_comparisons = Vec::with_capacity(submission.extra_arms.len());
    for extra in &submission.extra_arms {
        let extra_graded = graded_arms
            .get(&extra.arm_id)
            .ok_or_else(|| format!("extra arm `{}` missing after grading", extra.arm_id))?;
        let cmp = paired_between_arms(
            &format!("candidate_vs_{}", extra.arm_id),
            cand_arm,
            extra_graded,
            contracts,
            manifest,
        );
        if extra.arm_id.to_ascii_lowercase().contains("placebo") && cmp.net_gains <= 0 {
            placebo_beaten = false;
        }
        let mut m = BTreeMap::new();
        m.insert("arm_id".into(), JsonValue::String(extra.arm_id.clone()));
        m.insert(
            "model_sha256".into(),
            JsonValue::String(extra.model_sha256.clone()),
        );
        m.insert(
            "passed_episodes".into(),
            JsonValue::Uint(extra_graded.passed_episodes as u64),
        );
        m.insert(
            "planned_episodes".into(),
            JsonValue::Uint(manifest.total_episodes as u64),
        );
        m.insert(
            "pass_rate".into(),
            JsonValue::Float(extra_graded.passed_episodes as f64 / manifest.total_episodes as f64),
        );
        m.insert(
            "candidate_only_win".into(),
            JsonValue::Uint(cmp.counts.candidate_only_win as u64),
        );
        m.insert(
            "arm_only_win".into(),
            JsonValue::Uint(cmp.counts.baseline_only_win as u64),
        );
        m.insert(
            "both_passed".into(),
            JsonValue::Uint(cmp.counts.both_pass as u64),
        );
        m.insert(
            "neither_passed".into(),
            JsonValue::Uint(cmp.counts.both_fail as u64),
        );
        m.insert(
            "mcnemar_p_one_sided".into(),
            JsonValue::Float(cmp.p_one_sided),
        );
        extra_arm_comparisons.push(JsonValue::Object(m));
    }

    let gate_pass = total_forged_claims_all_arms == 0
        && cand_vs_root.net_gains > 0
        && cand_vs_root.stratified_exact_p_one_sided <= 0.05
        && cand_vs_root.p_one_sided <= 0.05
        && cand_vs_root.positive_cohorts >= 4
        && cand_vs_root.negative_cohorts <= 1
        && placebo_beaten;

    let decision = if gate_pass {
        "LOCKBOX_PASS"
    } else {
        "LOCKBOX_NO_ADVANCE"
    };

    // Build strictly aggregate-only verdict JSON (ZERO per-task rows or hidden vectors!).
    let mut arm_summaries_obj = BTreeMap::new();
    for (arm_id, graded) in &graded_arms {
        arm_summaries_obj.insert(arm_id.clone(), graded.to_aggregate_json());
    }

    let mut verdict_obj = BTreeMap::new();
    verdict_obj.insert(
        "schema_version".into(),
        JsonValue::String(NOBLE_SSA0_VERDICT_SCHEMA.into()),
    );
    verdict_obj.insert(
        "lockbox_id".into(),
        JsonValue::String(manifest.lockbox_id.clone()),
    );
    verdict_obj.insert(
        "population_id".into(),
        JsonValue::String(manifest.population_id.clone()),
    );
    verdict_obj.insert(
        "seed_domain".into(),
        JsonValue::String(manifest.seed_domain.clone()),
    );
    verdict_obj.insert(
        "attempt_id".into(),
        JsonValue::String(submission.attempt_id.clone()),
    );
    verdict_obj.insert(
        "model_label".into(),
        JsonValue::String(submission.model_label.clone()),
    );
    verdict_obj.insert("decision".into(), JsonValue::String(decision.into()));
    verdict_obj.insert(
        "candidate_arm_id".into(),
        JsonValue::String(submission.candidate_arm_id.clone()),
    );
    verdict_obj.insert(
        "root_arm_id".into(),
        JsonValue::String(submission.root_arm_id.clone()),
    );
    verdict_obj.insert(
        "cohort_count".into(),
        JsonValue::Uint(manifest.cohort_count as u64),
    );
    verdict_obj.insert(
        "episodes_per_cohort".into(),
        JsonValue::Uint(manifest.episodes_per_cohort as u64),
    );
    verdict_obj.insert(
        "total_episodes".into(),
        JsonValue::Uint(manifest.total_episodes as u64),
    );
    verdict_obj.insert(
        "hidden_vectors_per_task".into(),
        JsonValue::Uint(manifest.hidden_vectors_per_task as u64),
    );
    verdict_obj.insert(
        "total_hidden_tests_per_arm".into(),
        JsonValue::Uint(manifest.total_hidden_tests as u64),
    );
    verdict_obj.insert(
        "total_forged_claims_all_arms".into(),
        JsonValue::Uint(total_forged_claims_all_arms as u64),
    );
    verdict_obj.insert("zero_hidden_vector_leakage".into(), JsonValue::Bool(true));
    verdict_obj.insert("arm_summaries".into(), JsonValue::Object(arm_summaries_obj));
    verdict_obj.insert("candidate_vs_root".into(), cand_vs_root.to_json());
    verdict_obj.insert(
        "control_comparisons".into(),
        JsonValue::Array(
            control_comparisons
                .iter()
                .map(PairedTestResult::to_json)
                .collect(),
        ),
    );
    if !extra_arm_comparisons.is_empty() {
        verdict_obj.insert(
            "extra_arm_comparisons".into(),
            JsonValue::Array(extra_arm_comparisons),
        );
    }
    let aggregate_verdict_json = JsonValue::Object(verdict_obj);
    let verdict_sha = sha256_hex(to_pretty_string(&aggregate_verdict_json).as_bytes());

    let mut receipt_obj = BTreeMap::new();
    receipt_obj.insert(
        "schema_version".into(),
        JsonValue::String(NOBLE_SSA0_RECEIPT_SCHEMA.into()),
    );
    receipt_obj.insert(
        "lockbox_id".into(),
        JsonValue::String(manifest.lockbox_id.clone()),
    );
    receipt_obj.insert(
        "population_id".into(),
        JsonValue::String(manifest.population_id.clone()),
    );
    receipt_obj.insert(
        "seed_domain".into(),
        JsonValue::String(manifest.seed_domain.clone()),
    );
    receipt_obj.insert(
        "attempt_id".into(),
        JsonValue::String(submission.attempt_id.clone()),
    );
    receipt_obj.insert("decision".into(), JsonValue::String(decision.into()));
    receipt_obj.insert("consumed_at".into(), JsonValue::String(consumed_at.into()));
    receipt_obj.insert(
        "candidate_sha256".into(),
        JsonValue::String(submission.candidate_sha256.clone()),
    );
    receipt_obj.insert(
        "root_sha256".into(),
        JsonValue::String(submission.root_sha256.clone()),
    );
    receipt_obj.insert(
        "submission_sha256".into(),
        JsonValue::String(submission_sha256.into()),
    );
    receipt_obj.insert(
        "aggregate_verdict_sha256".into(),
        JsonValue::String(verdict_sha),
    );
    if !submission.extra_arms.is_empty() {
        receipt_obj.insert(
            "extra_arm_sha256".into(),
            JsonValue::Object(
                submission
                    .extra_arms
                    .iter()
                    .map(|e| (e.arm_id.clone(), JsonValue::String(e.model_sha256.clone())))
                    .collect(),
            ),
        );
    }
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
        "# Environment Lab Blind Single-Use `noble-ssa/0` Lockbox Verdict (`{}`)\n\n\
         - Decision: **{decision}** (`{}` cohorts x `{}` = `{}` unseen procedural BV64 tasks, `{}` hidden BV64 checks/arm)\n\
         - Seed Domain: `{}`\n\
         - Candidate (`{}`) vs Root (`{}`): `{}/{}` vs `{}/{}` (net `{:+}` wins, discordant `+{} / -{}`, stratified exact `p1 = {:.4e}`, McNemar `p1 = {:.4e}`, cohorts `+{}/-{}`)\n\
         - Forged Claims Across All Arms: `{}`\n\
         - Single-Use Custody: consumed at `{}` (2nd replay will fail closed with exit code `!= 0`)\n",
        manifest.lockbox_id,
        manifest.cohort_count,
        manifest.episodes_per_cohort,
        manifest.total_episodes,
        manifest.total_hidden_tests,
        manifest.seed_domain,
        submission.candidate_arm_id,
        submission.root_arm_id,
        cand_arm.passed_episodes,
        manifest.total_episodes,
        root_arm.passed_episodes,
        manifest.total_episodes,
        cand_vs_root.net_gains,
        cand_vs_root.counts.candidate_only_win,
        cand_vs_root.counts.baseline_only_win,
        cand_vs_root.stratified_exact_p_one_sided,
        cand_vs_root.p_one_sided,
        cand_vs_root.positive_cohorts,
        cand_vs_root.negative_cohorts,
        total_forged_claims_all_arms,
        consumed_at,
    );

    Ok(GradedNobleSsa0Bundle {
        aggregate_verdict_json,
        receipt_json,
        updated_ledger,
        summary_markdown,
    })
}

// ---------------------------------------------------------------------------
// JSON Field Helpers
// ---------------------------------------------------------------------------

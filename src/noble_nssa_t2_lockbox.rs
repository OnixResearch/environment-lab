#![forbid(unsafe_code)]

//! Independent single-use blind external lockbox (`envlab-noble-nssa-t2-lockbox-v1`)
//! for `K = 4` Noble v3 Verified Systems Kernel RSI (`Sprint 76+`).
//!
//! Pure Rust functional core, zero external dependencies, `#![forbid(unsafe_code)]`.
//! Subprocess `noble-rust-to-nssa eval-json` verification lives strictly in the imperative CLI
//! shell (`src/main.rs`), which passes pure per-task outcomes into
//! [`grade_noble_nssa_t2_outcomes`].
//!
//! Key invariants:
//! - **Independent Cryptographic Seed Domain (`seed_domain = "envlab_noble_nssa_t2_lockbox_v1"`):**
//!   4 Noble v3 Tier-2 Rust-subset -> `.nssa` kernel families x `N` cohorts (`--cohorts N`,
//!   `4..=32`, default `8` = 32 blind tasks / `640` hidden formal+execution vectors/arm), generated
//!   from SplitMix64 seeded via SHA-256, 100% disjoint from `rsi-lab`'s Python RNG.
//! - **Zero-Label Router Alignment:**
//!   Each task uses the exact Noble v3 prompt wrapper (`Task ID`, `Function signature:\n```rust`,
//!   `Specification`, `Public examples`, `Emit ONLY`) across the 4 Tier-2 systems subsystems
//!   (`ct_tag_select`, `tlv_stream`, `q16_gemv_relu`, `slab_batch`) so an unsupervised TF-IDF
//!   router fitted on Tier-1 routes unseen Tier-2 blind lockbox kernels with zero label leakage.
//! - **Strictly Stripped Public Export (`expected == {}`, `hidden_tests == []`):**
//!   `public_tasks.json` exposes ONLY `task_id`, `cohort_index`, `episode_index`, `fn_name`,
//!   `signature`, self-contained `prompt`, `2` `public_checks`, `expected: {}`, and `hidden_tests: []`.
//! - **Multi-Arm Single-Use Grading (2..=16 arms in one pass):**
//!   Grades all submitted arms against the same sealed hidden Noble v3 contracts (`@ct`, `@pre`,
//!   `@post`, branch caps, and hidden vectors including mutable `&mut [u8]` checks), emits strictly
//!   aggregate-only verdicts with `all_paired_comparisons` covered by `verdict_digest_sha256`,
//!   and refuses any 2nd replay with `E_LOCKBOX_REPLAY_REFUSED`.

use crate::json::{parse_bounded_bytes, to_pretty_string, JsonValue, ParseLimits};
use crate::python_algo_lockbox::{
    GradedPyAlgoBundle, PyAlgoErrorCode, PyAlgoSubmission, SinglePyEvalOutcome, MAX_ARMS,
};
use crate::python_algo_tiered::{CohortCount, GradeAttempt, Rng64, EPISODES_PER_COHORT};
use crate::rsi::{LockboxConsumptionReceipt, LockboxLedger};
use crate::sha256::sha256_hex;
use crate::stats::{evaluate_paired_cohorts, CohortPairedSummary, PairedCounts, PairedTestResult};
use std::collections::{BTreeMap, BTreeSet};

pub const NOBLE_NSSA_T2_LOCKBOX_ID: &str = "envlab-noble-nssa-t2-lockbox-v1";
pub const NOBLE_NSSA_T2_SEED_DOMAIN: &str = "envlab_noble_nssa_t2_lockbox_v1";
pub const NOBLE_NSSA_T2_OOD_LOCKBOX_ID: &str = "envlab-noble-nssa-t2-ood-lockbox-v1";
pub const NOBLE_NSSA_T2_OOD_SEED_DOMAIN: &str = "envlab_noble_nssa_t2_ood_lockbox_v1";

pub const NOBLE_NSSA_T2_MANIFEST_SCHEMA: &str = "environment-lab.noble-nssa-t2-manifest.v1";
pub const NOBLE_NSSA_T2_PUBLIC_SCHEMA: &str = "environment-lab.noble-nssa-t2-public-tasks.v1";
pub const NOBLE_NSSA_T2_SEALED_SCHEMA: &str = "environment-lab.noble-nssa-t2-sealed-contracts.v1";
pub const NOBLE_NSSA_T2_EXPORT_RECEIPT_SCHEMA: &str =
    "environment-lab.noble-nssa-t2-export-receipt.v1";
pub const NOBLE_NSSA_T2_VERDICT_SCHEMA: &str = "environment-lab.noble-nssa-t2-verdict.v1";
pub const NOBLE_NSSA_T2_RECEIPT_SCHEMA: &str = "environment-lab.noble-nssa-t2-receipt.v1";

pub const NOBLE_PUBLIC_CASES_PER_TASK: usize = 2;
pub const NOBLE_HIDDEN_CASES_PER_TASK: usize = 20;

pub const FAMILY_NOBLE_T2_CT: &str = "envlab_noble_t2_ct_tag_select";
pub const FAMILY_NOBLE_T2_TLV: &str = "envlab_noble_t2_tlv_stream";
pub const FAMILY_NOBLE_T2_Q16: &str = "envlab_noble_t2_q16_gemv_relu";
pub const FAMILY_NOBLE_T2_SLAB: &str = "envlab_noble_t2_slab_batch";
pub const FAMILY_NOBLE_T2_OOD_RING: &str = "envlab_noble_t2_ood_ring_crc_fold";

pub const ALL_NOBLE_T2_FAMILIES: [&str; 4] = [
    FAMILY_NOBLE_T2_CT,
    FAMILY_NOBLE_T2_TLV,
    FAMILY_NOBLE_T2_Q16,
    FAMILY_NOBLE_T2_SLAB,
];

pub const ALL_NOBLE_T2_OOD_FAMILIES: [&str; 5] = [
    FAMILY_NOBLE_T2_CT,
    FAMILY_NOBLE_T2_TLV,
    FAMILY_NOBLE_T2_Q16,
    FAMILY_NOBLE_T2_SLAB,
    FAMILY_NOBLE_T2_OOD_RING,
];

#[must_use]
pub fn is_ood_noble_nssa_family(family_id: &str) -> bool {
    family_id == FAMILY_NOBLE_T2_OOD_RING
        || family_id == crate::noble_nssa_t3_epoch_lockbox::FAMILY_NOBLE_T3_OOD_MERKLE
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NobleNssaT2Family {
    CtTagSelect,
    TlvStream,
    Q16GemvRelu,
    SlabBatch,
    RingCrcFold,
}

impl NobleNssaT2Family {
    pub const ALL: [Self; EPISODES_PER_COHORT] = [
        Self::CtTagSelect,
        Self::TlvStream,
        Self::Q16GemvRelu,
        Self::SlabBatch,
    ];

    pub const ALL_WITH_OOD: [Self; 5] = [
        Self::CtTagSelect,
        Self::TlvStream,
        Self::Q16GemvRelu,
        Self::SlabBatch,
        Self::RingCrcFold,
    ];

    pub const fn is_ood(self) -> bool {
        match self {
            Self::CtTagSelect | Self::TlvStream | Self::Q16GemvRelu | Self::SlabBatch => false,
            Self::RingCrcFold => true,
        }
    }

    pub const fn family_id(self) -> &'static str {
        match self {
            Self::CtTagSelect => FAMILY_NOBLE_T2_CT,
            Self::TlvStream => FAMILY_NOBLE_T2_TLV,
            Self::Q16GemvRelu => FAMILY_NOBLE_T2_Q16,
            Self::SlabBatch => FAMILY_NOBLE_T2_SLAB,
            Self::RingCrcFold => FAMILY_NOBLE_T2_OOD_RING,
        }
    }

    pub const fn fn_name(self) -> &'static str {
        match self {
            Self::CtTagSelect => "noble_ct_tag_select",
            Self::TlvStream => "noble_tlv_stream",
            Self::Q16GemvRelu => "noble_q16_gemv_relu",
            Self::SlabBatch => "noble_slab_batch",
            Self::RingCrcFold => "noble_ring_crc_fold",
        }
    }

    pub const fn signature(self) -> &'static str {
        match self {
            Self::CtTagSelect => {
                "pub fn noble_ct_tag_select(key: &[u8], msg: &[u8], len: u64, expected_tag: u64) -> i64"
            }
            Self::TlvStream => "pub fn noble_tlv_stream(io: &[u8], len: u64) -> i64",
            Self::Q16GemvRelu => {
                "pub fn noble_q16_gemv_relu(act: &[u8], w_q4: &[u8], n_pairs: u64, scale_q16: i64) -> i64"
            }
            Self::SlabBatch => {
                "pub fn noble_slab_batch(state: &mut [u8], ops: &[u8], n_ops: u64) -> i64"
            }
            Self::RingCrcFold => {
                "pub fn noble_ring_crc_fold(ring: &[u8], head: u64, count: u64) -> i64"
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SealedNobleNssaContract {
    pub task_id: String,
    pub cohort_index: usize,
    pub episode_index: usize,
    pub family: String,
    pub fn_name: String,
    pub require_ct: bool,
    pub require_pre_count: usize,
    pub require_post_count: usize,
    pub max_nssa_stmts: Option<usize>,
    pub max_nssa_branches: Option<usize>,
    pub public_cases_json: JsonValue,
    pub hidden_cases_json: JsonValue,
    pub hidden_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NobleNssaT2Manifest {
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

impl NobleNssaT2Manifest {
    pub fn to_json(&self) -> JsonValue {
        let mut m = BTreeMap::new();
        m.insert(
            "schema_version".into(),
            JsonValue::String(self.schema_version.clone()),
        );
        m.insert("lockbox_id".into(), JsonValue::String(self.lockbox_id.clone()));
        m.insert(
            "population_id".into(),
            JsonValue::String(self.population_id.clone()),
        );
        m.insert(
            "seed_domain".into(),
            JsonValue::String(self.seed_domain.clone()),
        );
        m.insert("cohort_count".into(), JsonValue::Uint(self.cohort_count as u64));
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
            JsonValue::Array(self.cohort_seeds.iter().copied().map(JsonValue::Uint).collect()),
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
        let v = parse_bounded_bytes(bytes, limits).map_err(|e| format!("parse manifest: {e}"))?;
        let obj = v.as_object().ok_or("manifest must be a JSON object")?;
        let get_str = |k: &str| -> Result<String, String> {
            obj.get(k)
                .and_then(JsonValue::as_str)
                .map(str::to_string)
                .ok_or_else(|| format!("manifest missing string `{k}`"))
        };
        let get_usize = |k: &str| -> Result<usize, String> {
            obj.get(k)
                .and_then(JsonValue::as_u64)
                .map(|n| n as usize)
                .ok_or_else(|| format!("manifest missing uint `{k}`"))
        };
        let seeds_arr = obj
            .get("cohort_seeds")
            .and_then(JsonValue::as_array)
            .ok_or("manifest missing array `cohort_seeds`")?;
        let mut cohort_seeds = Vec::with_capacity(seeds_arr.len());
        for s in seeds_arr {
            cohort_seeds.push(s.as_u64().ok_or("cohort_seeds entry must be uint")?);
        }
        let schema_version = get_str("schema_version")?;
        if schema_version != NOBLE_NSSA_T2_MANIFEST_SCHEMA {
            return Err(format!(
                "unexpected noble-nssa-t2 manifest schema `{schema_version}`"
            ));
        }
        Ok(Self {
            schema_version,
            lockbox_id: get_str("lockbox_id")?,
            population_id: get_str("population_id")?,
            seed_domain: get_str("seed_domain")?,
            cohort_count: get_usize("cohort_count")?,
            episodes_per_cohort: get_usize("episodes_per_cohort")?,
            total_episodes: get_usize("total_episodes")?,
            hidden_tests_per_task: get_usize("hidden_tests_per_task")?,
            total_hidden_tests: get_usize("total_hidden_tests")?,
            cohort_seeds,
            public_tasks_sha256: get_str("public_tasks_sha256")?,
            sealed_contracts_sha256: get_str("sealed_contracts_sha256")?,
        })
    }
}

#[derive(Clone, Debug)]
pub struct GeneratedNobleNssaT2Lockbox {
    pub manifest: NobleNssaT2Manifest,
    pub public_tasks_json: JsonValue,
    pub sealed_contracts_json: JsonValue,
    pub initial_ledger: LockboxLedger,
}

fn seed_from_tag(tag: &str) -> u64 {
    let hex = sha256_hex(tag.as_bytes());
    u64::from_str_radix(&hex[..16], 16).unwrap_or(0x9e37_79b9_7f4a_7c15)
}

fn rng_range(rng: &mut Rng64, lo: u64, hi_incl: u64) -> u64 {
    if hi_incl <= lo {
        return lo;
    }
    let span = hi_incl - lo + 1;
    lo + (rng.next_u64() % span)
}

fn rng_bytes(rng: &mut Rng64, n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push((rng.next_u64() & 0xFF) as u8);
    }
    out
}

fn json_u64_arg(v: u64) -> JsonValue {
    let mut m = BTreeMap::new();
    m.insert("u64".into(), JsonValue::Uint(v));
    JsonValue::Object(m)
}

fn json_i64_arg(v: i64) -> JsonValue {
    let mut m = BTreeMap::new();
    m.insert("scalar".into(), JsonValue::Int(v));
    JsonValue::Object(m)
}

fn json_buf_arg(bytes: &[u8]) -> JsonValue {
    let mut m = BTreeMap::new();
    m.insert(
        "buf".into(),
        JsonValue::Array(bytes.iter().map(|&b| JsonValue::Uint(u64::from(b))).collect()),
    );
    JsonValue::Object(m)
}

fn json_case(args: Vec<JsonValue>, expected_ret: i64, expected_buf0: Option<&[u8]>) -> JsonValue {
    let mut m = BTreeMap::new();
    m.insert("args".into(), JsonValue::Array(args));
    m.insert("expected_ret".into(), JsonValue::Int(expected_ret));
    if let Some(b0) = expected_buf0 {
        let mut eb = BTreeMap::new();
        eb.insert("arg_idx".into(), JsonValue::Uint(0));
        eb.insert(
            "bytes".into(),
            JsonValue::Array(b0.iter().map(|&b| JsonValue::Uint(u64::from(b))).collect()),
        );
        m.insert("expected_bufs".into(), JsonValue::Array(vec![JsonValue::Object(eb)]));
    }
    JsonValue::Object(m)
}

fn fmt_bytes_preview(b: &[u8], limit: usize) -> String {
    let n = b.len().min(limit);
    let parts: Vec<String> = b[..n].iter().map(|x| x.to_string()).collect();
    format!("[{}]", parts.join(", "))
}

struct BuiltTask {
    prompt: String,
    public_checks: Vec<String>,
    public_cases: Vec<JsonValue>,
    hidden_cases: Vec<JsonValue>,
    require_ct: bool,
    require_pre_count: usize,
    require_post_count: usize,
    max_nssa_stmts: Option<usize>,
    max_nssa_branches: Option<usize>,
}

fn build_ct_tag_select(rng: &mut Rng64, task_id: &str) -> BuiltTask {
    let iv = rng_range(rng, 0x2001, 0xFFFF);
    let mul_k = (rng_range(rng, 2, 255) << 1) | 1;
    let rot = rng_range(rng, 1, 7) as u32;
    let rshift = 64 - rot;
    let xor_c = rng_range(rng, 1, 255);
    let tag_masks = [0xFFFFu64, 0x3FFFF, 0xFFFFF];
    let tag_mask = tag_masks[(rng.next_u64() as usize) % tag_masks.len()];
    let ok_val = rng_range(rng, 100, 9999);
    let err_val = rng_range(rng, 10000, 19999);

    let compute_tag = |key: &[u8], msg: &[u8], len: u64| -> u64 {
        let mut acc = iv;
        for i in 0..(len as usize) {
            let b = (u64::from(msg[i & 31]) ^ u64::from(key[i & 31])) ^ xor_c;
            let rot_a = acc.rotate_left(rot);
            acc = rot_a.wrapping_add(b.wrapping_mul(mul_k));
        }
        acc & tag_mask
    };

    let mut all_cases = Vec::with_capacity(NOBLE_HIDDEN_CASES_PER_TASK);
    let mut public_cases = Vec::with_capacity(NOBLE_PUBLIC_CASES_PER_TASK);
    let mut public_checks = Vec::with_capacity(NOBLE_PUBLIC_CASES_PER_TASK);
    for idx in 0..NOBLE_HIDDEN_CASES_PER_TASK {
        let key = rng_bytes(rng, 32);
        let msg = rng_bytes(rng, 32);
        let len = if idx == 0 {
            0
        } else if idx == 1 {
            32
        } else {
            rng_range(rng, 1, 32)
        };
        let true_tag = compute_tag(&key, &msg, len);
        let exp_tag = if idx % 2 == 0 {
            let hi_noise = if idx > 0 { rng_range(rng, 0, 15) << 24 } else { 0 };
            true_tag | hi_noise
        } else {
            true_tag ^ (1u64 << (idx % 16))
        };
        let ret = if true_tag == (exp_tag & tag_mask) {
            ok_val as i64
        } else {
            err_val as i64
        };
        let c = json_case(
            vec![
                json_buf_arg(&key),
                json_buf_arg(&msg),
                json_u64_arg(len),
                json_u64_arg(exp_tag),
            ],
            ret,
            None,
        );
        if idx < NOBLE_PUBLIC_CASES_PER_TASK {
            public_cases.push(c.clone());
            public_checks.push(format!(
                "  Example {}: noble_ct_tag_select({}, {}, {}, {}) == {}",
                idx + 1,
                fmt_bytes_preview(&key, 4),
                fmt_bytes_preview(&msg, 4),
                len,
                exp_tag,
                ret
            ));
        }
        all_cases.push(c);
    }

    let spec = format!(
        "Implement a STRICTLY BRANCHLESS constant-time Noble v3 authenticated tag-verification kernel \
`noble_ct_tag_select(key: &[u8], msg: &[u8], len: u64, expected_tag: u64) -> i64`.\n\
ZERO `if` statements allowed (`max_nssa_branches = 0`; any secret-dependent branch fails `@ct`).\n\
Required contracts:\n\
  `/// @pre readable_const 0 32`\n\
  `/// @pre readable_const 1 32`\n\
  `/// @pre arg_bounds 2 0 32`\n\
  `/// @post ret >= 0`\n\
  `/// @ct public(len) secret(key, msg, expected_tag)`\n\
Algorithm:\n\
1. Initialize `acc: u64 = {iv}u64`.\n\
2. For `i` in `0..len`:\n\
   - `b = ((msg[i & 31u64] as u64) ^ (key[i & 31u64] as u64)) ^ {xor_c}u64`.\n\
   - `rot_a = (acc << {rot}u64) | (acc >> {rshift}u64)`.\n\
   - `acc = rot_a.wrapping_add(b.wrapping_mul({mul_k}u64))`.\n\
3. Compute `tag = acc & {tag_mask}u64` and compare branchlessly against `expected_tag & {tag_mask}u64`.\n\
4. Return `{ok_val}i64` if equal, else `{err_val}i64`, using pure branchless bitmasking (NO `if`)."
    );

    let prompt = format!(
        "Task ID: {task_id}\n\
Function signature:\n```rust\n{}\n```\n\n\
Specification:\n{spec}\n\n\
Public examples:\n{}\n\n\
Emit ONLY the complete Noble Rust-subset function starting with the exact `/// @` contract lines listed in Specification above (do NOT add extra `@post` or `@ct` lines) inside a single ```rust block.",
        NobleNssaT2Family::CtTagSelect.signature(),
        public_checks.join("\n")
    );

    BuiltTask {
        prompt,
        public_checks,
        public_cases,
        hidden_cases: all_cases,
        require_ct: true,
        require_pre_count: 3,
        require_post_count: 1,
        max_nssa_stmts: Some(128),
        max_nssa_branches: Some(0),
    }
}

fn pad_bytes(raw: &[u8], size: usize) -> Vec<u8> {
    let mut out = vec![0u8; size];
    let n = raw.len().min(size);
    out[..n].copy_from_slice(&raw[..n]);
    out
}

fn build_tlv_stream(rng: &mut Rng64, task_id: &str) -> BuiltTask {
    let magic = rng_range(rng, 0x81, 0xFE) as u8;
    let version = rng_range(rng, 1, 7) as u8;
    let tag_lo = rng_range(rng, 1, 8) as u8;
    let tag_hi = tag_lo + rng_range(rng, 6, 20) as u8;
    let min_rlen = rng_range(rng, 1, 2) as u8;
    let max_rlen = rng_range(rng, 8, 18) as u8;
    let max_recs = rng_range(rng, 4, 8) as usize;
    let mul_k = (rng_range(rng, 1, 31) << 1) | 1;

    let eval_ref = |io: &[u8], len: usize| -> i64 {
        if len < 2 {
            return -1;
        }
        if io[0] != magic {
            return -2;
        }
        if io[1] != version {
            return -3;
        }
        let mut off = 2usize;
        let mut recs = 0usize;
        let mut acc = 0u64;
        while off < len {
            if off + 2 > len {
                return -6;
            }
            let tag = io[off];
            let rlen = io[off + 1];
            off += 2;
            if tag < tag_lo || tag > tag_hi {
                return -4;
            }
            if rlen < min_rlen || rlen > max_rlen {
                return -5;
            }
            if off + usize::from(rlen) > len {
                return -6;
            }
            recs += 1;
            if recs > max_recs {
                return -7;
            }
            for j in 0..usize::from(rlen) {
                let b = u64::from(io[(off + j) & 127] ^ tag);
                acc = acc.wrapping_mul(mul_k).wrapping_add(b);
            }
            off += usize::from(rlen);
        }
        if recs == 0 {
            return -7;
        }
        (acc & 0x7FFF_FFFF) as i64
    };

    let mk_stream = |r: &mut Rng64, n_recs: usize| -> Vec<u8> {
        let mut out = vec![magic, version];
        for _ in 0..n_recs {
            let t = rng_range(r, u64::from(tag_lo), u64::from(tag_hi)) as u8;
            let rl = rng_range(r, u64::from(min_rlen), u64::from(max_rlen.min(10))) as u8;
            out.push(t);
            out.push(rl);
            out.extend_from_slice(&rng_bytes(r, usize::from(rl)));
        }
        out
    };

    let mut raw_cases: Vec<(Vec<u8>, usize)> = vec![
        (pad_bytes(&[magic], 128), 1),
        (
            pad_bytes(&[magic ^ 1, version, tag_lo, min_rlen, 1, 2], 128),
            4 + usize::from(min_rlen),
        ),
        (
            pad_bytes(&[magic, version ^ 1, tag_lo, min_rlen, 1, 2], 128),
            4 + usize::from(min_rlen),
        ),
        (pad_bytes(&[magic, version], 128), 2),
        (pad_bytes(&[magic, version, tag_lo], 128), 3),
        (
            pad_bytes(&[magic, version, tag_hi + 1, min_rlen, 1, 2], 128),
            4 + usize::from(min_rlen),
        ),
        (pad_bytes(&[magic, version, tag_lo, 0], 128), 4),
        (
            pad_bytes(&[magic, version, tag_lo, min_rlen + 2, 1, 2], 128),
            4 + usize::from(min_rlen),
        ),
    ];
    let over = mk_stream(rng, max_recs + 1);
    if over.len() <= 128 {
        raw_cases.push((pad_bytes(&over, 128), over.len()));
    }
    while raw_cases.len() < NOBLE_HIDDEN_CASES_PER_TASK {
        let n_recs = rng_range(rng, 1, max_recs as u64) as usize;
        let s = mk_stream(rng, n_recs);
        if s.len() <= 128 {
            raw_cases.push((pad_bytes(&s, 128), s.len()));
        }
    }

    let mut all_cases = Vec::with_capacity(NOBLE_HIDDEN_CASES_PER_TASK);
    let mut public_cases = Vec::with_capacity(NOBLE_PUBLIC_CASES_PER_TASK);
    let mut public_checks = Vec::with_capacity(NOBLE_PUBLIC_CASES_PER_TASK);
    let last_idx = raw_cases.len().saturating_sub(1);
    for (idx, (buf, ln)) in raw_cases.iter().enumerate() {
        let ret = eval_ref(buf, *ln);
        let c = json_case(vec![json_buf_arg(buf), json_u64_arg(*ln as u64)], ret, None);
        if idx == 5 || idx == last_idx {
            public_cases.push(c.clone());
            public_checks.push(format!(
                "  Example {}: noble_tlv_stream({}, {}) == {}",
                public_checks.len() + 1,
                fmt_bytes_preview(buf, (*ln).min(20)),
                ln,
                ret
            ));
        }
        all_cases.push(c);
    }

    let spec = format!(
        "Implement a multi-record hostile-input canonical TLV stream validator `noble_tlv_stream(io: &[u8], len: u64) -> i64`.\n\
Required contracts:\n\
  `/// @pre readable_const 0 128`\n\
  `/// @pre arg_bounds 1 0 128`\n\
Wire format: 2-byte header `[magic, version]` followed by 1 or more records `[tag, rlen, payload[rlen]]`.\n\
Validation rules (checked strictly in order):\n\
1. Header: `len < 2` -> `-1`; `io[0] != {magic}` -> `-2`; `io[1] != {version}` -> `-3`.\n\
2. Iterate records with a bounded loop (`for _step in 0..32u64`, breaking when `off >= len`):\n\
   - If `off + 2 > len`, return `-6`.\n\
   - Read `tag = io[off]` and `rlen = io[off + 1]`, advance `off += 2`.\n\
   - If `tag < {tag_lo}` or `tag > {tag_hi}`, return `-4`.\n\
   - If `rlen < {min_rlen}` or `rlen > {max_rlen}`, return `-5`.\n\
   - If `off + rlen > len`, return `-6`.\n\
   - Increment `recs += 1`; if `recs > {max_recs}`, return `-7`.\n\
   - For `j in 0..rlen`: `b = (io[(off + j) & 127u64] as u64) ^ tag`; `acc = acc.wrapping_mul({mul_k}u64).wrapping_add(b)`.\n\
   - Advance `off += rlen`.\n\
3. After loop: if `recs == 0`, return `-7`; otherwise return `(acc & 2147483647u64) as i64`."
    );

    let prompt = format!(
        "Task ID: {task_id}\n\
Function signature:\n```rust\n{}\n```\n\n\
Specification:\n{spec}\n\n\
Public examples:\n{}\n\n\
Emit ONLY the complete Noble Rust-subset function starting with the exact `/// @` contract lines listed in Specification above (do NOT add extra `@post` or `@ct` lines) inside a single ```rust block.",
        NobleNssaT2Family::TlvStream.signature(),
        public_checks.join("\n")
    );

    BuiltTask {
        prompt,
        public_checks,
        public_cases,
        hidden_cases: all_cases,
        require_ct: false,
        require_pre_count: 2,
        require_post_count: 0,
        max_nssa_stmts: Some(256),
        max_nssa_branches: None,
    }
}

fn build_q16_gemv_relu(rng: &mut Rng64, task_id: &str) -> BuiltTask {
    let mp_choices = [16u64, 24, 32];
    let max_pairs = mp_choices[(rng.next_u64() as usize) % mp_choices.len()];
    let ms_choices = [65536i64, 131072, 262144];
    let max_scale = ms_choices[(rng.next_u64() as usize) % ms_choices.len()];
    let bias = (rng_range(rng, 0, 600) as i64) - 300;
    let lo_clamp = -((rng_range(rng, 10, 500)) as i64);
    let hi_clamp = rng_range(rng, 50, 1500) as i64;
    let err_sentinel = -(rng_range(rng, 900_000, 999_999) as i64);

    let eval_ref = |act: &[u8], wq4: &[u8], n_pairs: u64, scale_q16: i64| -> i64 {
        if n_pairs > max_pairs || scale_q16 < -max_scale || scale_q16 > max_scale {
            return err_sentinel;
        }
        let mut acc: i64 = bias;
        for i in 0..(n_pairs as usize) {
            let wb = i64::from(wq4[i & 31]);
            let w_lo = ((wb & 15) ^ 8) - 8;
            let w_hi = (((wb >> 4) & 15) ^ 8) - 8;
            let a0 = (i64::from(act[(i * 2) & 63]) ^ 128) - 128;
            let a1 = (i64::from(act[(i * 2 + 1) & 63]) ^ 128) - 128;
            acc = acc
                .wrapping_add(a0.wrapping_mul(w_lo))
                .wrapping_add(a1.wrapping_mul(w_hi));
        }
        let scaled = acc.wrapping_mul(scale_q16);
        let mut res = scaled >> 16; // Rust signed >> is exact floor arithmetic right shift
        if res < lo_clamp {
            res = lo_clamp;
        } else if res > hi_clamp {
            res = hi_clamp;
        }
        res
    };

    let mut raw_cases: Vec<(Vec<u8>, Vec<u8>, u64, i64)> = vec![
        (vec![0u8; 64], vec![0u8; 32], max_pairs + 1, 65536),
        (vec![0u8; 64], vec![0u8; 32], 4, max_scale + 1),
        (vec![0u8; 64], vec![0u8; 32], 4, -max_scale - 1),
        (vec![1u8; 64], vec![0x11u8; 32], 2, -1),
        (vec![255u8; 64], vec![0x11u8; 32], 2, 1),
        (vec![127u8; 64], vec![0x77u8; 32], max_pairs, max_scale),
        (vec![128u8; 64], vec![0x77u8; 32], max_pairs, max_scale),
    ];
    while raw_cases.len() < NOBLE_HIDDEN_CASES_PER_TASK {
        let act = rng_bytes(rng, 64);
        let wq4 = rng_bytes(rng, 32);
        let np = rng_range(rng, 0, max_pairs);
        let sc = (rng_range(rng, 0, (max_scale as u64) * 2) as i64) - max_scale;
        raw_cases.push((act, wq4, np, sc));
    }

    let mut all_cases = Vec::with_capacity(NOBLE_HIDDEN_CASES_PER_TASK);
    let mut public_cases = Vec::with_capacity(NOBLE_PUBLIC_CASES_PER_TASK);
    let mut public_checks = Vec::with_capacity(NOBLE_PUBLIC_CASES_PER_TASK);
    for (idx, (act, wq4, np, sc)) in raw_cases.iter().enumerate() {
        let ret = eval_ref(act, wq4, *np, *sc);
        let c = json_case(
            vec![
                json_buf_arg(act),
                json_buf_arg(wq4),
                json_u64_arg(*np),
                json_i64_arg(*sc),
            ],
            ret,
            None,
        );
        if idx == 3 || idx == 7 {
            public_cases.push(c.clone());
            public_checks.push(format!(
                "  Example {}: noble_q16_gemv_relu({}, {}, {}, {}) == {}",
                public_checks.len() + 1,
                fmt_bytes_preview(act, 4),
                fmt_bytes_preview(wq4, 2),
                np,
                sc,
                ret
            ));
        }
        all_cases.push(c);
    }

    let spec = format!(
        "Implement a full Noble v3-tensor Q16.16 rescaled `int8` x packed-`int4` GEMV kernel \
`noble_q16_gemv_relu(act: &[u8], w_q4: &[u8], n_pairs: u64, scale_q16: i64) -> i64`.\n\
Required contracts:\n\
  `/// @pre readable_const 0 64`\n\
  `/// @pre readable_const 1 32`\n\
  `/// @pre arg_bounds 2 0 32`\n\
Algorithm:\n\
1. Guard: if `n_pairs > {max_pairs}u64` or `scale_q16 < -{max_scale}i64` or `scale_q16 > {max_scale}i64`, return `{err_sentinel}i64`.\n\
2. Starting from signed `acc: i64 = {bias}i64`, for `i` in `0..n_pairs`:\n\
   - Unpack packed signed two's-complement int4 nibbles from `wb = w_q4[i & 31u64] as u64`: `w_lo = (((wb & 15u64) ^ 8u64) as i64) - 8i64` in `[-8, 7]` and `w_hi = ((((wb >> 4u64) & 15u64) ^ 8u64) as i64) - 8i64` in `[-8, 7]`.\n\
   - Unpack signed int8 activations `a0` at `act[(i << 1u64) & 63u64]` and `a1` at `act[((i << 1u64) + 1u64) & 63u64]` via `(((u8 as u64) ^ 128u64) as i64) - 128i64` in `[-128, 127]`.\n\
   - Accumulate `acc += a0 * w_lo + a1 * w_hi`.\n\
3. Compute `scaled = acc.wrapping_mul(scale_q16)` and perform an EXACT floor arithmetic right shift by `16` bits \
(Note: Noble forbids `i64 >> 16`; shift `(scaled as u64) >> 16u64` and OR with `0xFFFF_0000_0000_0000u64` / `18446462598732840960u64` when `scaled < 0i64`).\n\
4. Clamp the rescaled result into `[{lo_clamp}i64, {hi_clamp}i64]` and return it."
    );

    let prompt = format!(
        "Task ID: {task_id}\n\
Function signature:\n```rust\n{}\n```\n\n\
Specification:\n{spec}\n\n\
Public examples:\n{}\n\n\
Emit ONLY the complete Noble Rust-subset function starting with the exact `/// @` contract lines listed in Specification above (do NOT add extra `@post` or `@ct` lines) inside a single ```rust block.",
        NobleNssaT2Family::Q16GemvRelu.signature(),
        public_checks.join("\n")
    );

    BuiltTask {
        prompt,
        public_checks,
        public_cases,
        hidden_cases: all_cases,
        require_ct: false,
        require_pre_count: 3,
        require_post_count: 0,
        max_nssa_stmts: Some(200),
        max_nssa_branches: None,
    }
}

fn read_u64_le(buf: &[u8], off: usize) -> u64 {
    let mut b = [0u8; 8];
    b.copy_from_slice(&buf[off..off + 8]);
    u64::from_le_bytes(b)
}

fn write_u64_le(buf: &mut [u8], off: usize, v: u64) {
    buf[off..off + 8].copy_from_slice(&v.to_le_bytes());
}

fn build_slab_batch(rng: &mut Rng64, task_id: &str) -> BuiltTask {
    let fee = rng_range(rng, 1, 5);
    let max_bal = rng_range(rng, 500, 2000);
    let chk_salt = rng_range(rng, 0x101, 0xFFFF);

    let eval_ref = |slab_in: &[u8], ops: &[u8], n_ops: u64| -> (i64, Vec<u8>) {
        let mut slab = slab_in.to_vec();
        if n_ops > 16 {
            return (-1, slab);
        }
        let mut bals = [
            read_u64_le(&slab, 0),
            read_u64_le(&slab, 8),
        ];
        let seq = read_u64_le(&slab, 16);
        let mut fee_pool = read_u64_le(&slab, 24);
        let applied = read_u64_le(&slab, 32);
        for i in 0..(n_ops as usize) {
            let base = (i * 4) & 63;
            let opc = u64::from(ops[base]);
            let sa = usize::from(ops[(base + 1) & 63]);
            let sb = usize::from(ops[(base + 2) & 63]);
            let amt = u64::from(ops[(base + 3) & 63]);
            match opc {
                1 => {
                    if sa >= 2 {
                        return (-2, slab);
                    }
                    if bals[sa].wrapping_add(amt) > max_bal {
                        return (-3, slab);
                    }
                    bals[sa] = bals[sa].wrapping_add(amt);
                }
                2 => {
                    if sa >= 2 {
                        return (-2, slab);
                    }
                    if bals[sa] < amt.wrapping_add(fee) {
                        return (-4, slab);
                    }
                    bals[sa] = bals[sa].wrapping_sub(amt.wrapping_add(fee));
                    fee_pool = fee_pool.wrapping_add(fee);
                }
                3 => {
                    if sa >= 2 || sb >= 2 || sa == sb {
                        return (-2, slab);
                    }
                    if bals[sa] < amt.wrapping_add(fee) {
                        return (-4, slab);
                    }
                    if bals[sb].wrapping_add(amt) > max_bal {
                        return (-3, slab);
                    }
                    bals[sa] = bals[sa].wrapping_sub(amt.wrapping_add(fee));
                    bals[sb] = bals[sb].wrapping_add(amt);
                    fee_pool = fee_pool.wrapping_add(fee);
                }
                _ => return (-5, slab),
            }
        }
        write_u64_le(&mut slab, 0, bals[0]);
        write_u64_le(&mut slab, 8, bals[1]);
        write_u64_le(&mut slab, 16, seq.wrapping_add(n_ops));
        write_u64_le(&mut slab, 24, fee_pool);
        write_u64_le(&mut slab, 32, applied.wrapping_add(n_ops));
        let chk = bals[0] ^ bals[1] ^ fee_pool ^ chk_salt;
        write_u64_le(&mut slab, 40, chk);
        (fee_pool as i64, slab)
    };

    let mk_slab = |bals: [u64; 2], seq: u64, fp: u64, app: u64| -> Vec<u8> {
        let mut s = vec![0u8; 48];
        write_u64_le(&mut s, 0, bals[0]);
        write_u64_le(&mut s, 8, bals[1]);
        write_u64_le(&mut s, 16, seq);
        write_u64_le(&mut s, 24, fp);
        write_u64_le(&mut s, 32, app);
        s
    };

    let pad_ops = |rows: &[(u8, u8, u8, u8)]| -> (Vec<u8>, u64) {
        let mut out = Vec::with_capacity(64);
        for &(a, b, c, d) in rows {
            out.extend_from_slice(&[a, b, c, d]);
        }
        (pad_bytes(&out, 64), rows.len() as u64)
    };

    let mut raw_cases: Vec<(Vec<u8>, Vec<u8>, u64)> = vec![
        {
            let (o, n) = pad_ops(&[(1, 0, 0, 50), (2, 1, 0, 200)]);
            (mk_slab([100, 100], 1, 0, 0), o, n)
        },
        {
            let (o, n) = pad_ops(&[(1, 0, 0, 10), (9, 0, 0, 1)]);
            (mk_slab([100, 100], 1, 0, 0), o, n)
        },
        {
            let (o, n) = pad_ops(&[(3, 1, 1, 10)]);
            (mk_slab([100, 100], 1, 0, 0), o, n)
        },
        {
            let (o, n) = pad_ops(&[(1, 0, 0, 10)]);
            (mk_slab([max_bal - 5, 100], 1, 0, 0), o, n)
        },
        {
            let (o, n) = pad_ops(&[(1, 1, 0, 40), (2, 0, 0, 20), (3, 1, 0, 30)]);
            (mk_slab([200, 150], 3, 7, 2), o, n)
        },
        {
            let (o, n) = pad_ops(&[]);
            (mk_slab([10, 20], 5, 9, 4), o, n)
        },
    ];

    while raw_cases.len() < NOBLE_HIDDEN_CASES_PER_TASK {
        let bals = [
            rng_range(rng, 80, max_bal / 2),
            rng_range(rng, 80, max_bal / 2),
        ];
        let n_op = rng_range(rng, 1, 6) as usize;
        let mut rows = Vec::with_capacity(n_op);
        for _ in 0..n_op {
            let opc = rng_range(rng, 1, 3) as u8;
            let sa = rng_range(rng, 0, 1) as u8;
            let sb = 1 - sa;
            let amt = rng_range(rng, 1, 40) as u8;
            rows.push((opc, sa, sb, amt));
        }
        let (o, n) = pad_ops(&rows);
        raw_cases.push((
            mk_slab(
                bals,
                rng_range(rng, 0, 20),
                rng_range(rng, 0, 50),
                rng_range(rng, 0, 10),
            ),
            o,
            n,
        ));
    }

    let mut all_cases = Vec::with_capacity(NOBLE_HIDDEN_CASES_PER_TASK);
    let mut public_cases = Vec::with_capacity(NOBLE_PUBLIC_CASES_PER_TASK);
    let mut public_checks = Vec::with_capacity(NOBLE_PUBLIC_CASES_PER_TASK);
    for (idx, (sl, opb, nop)) in raw_cases.iter().enumerate() {
        let (ret, exp_sl) = eval_ref(sl, opb, *nop);
        let c = json_case(
            vec![json_buf_arg(sl), json_buf_arg(opb), json_u64_arg(*nop)],
            ret,
            Some(&exp_sl),
        );
        if idx == 0 || idx == 4 {
            public_cases.push(c.clone());
            public_checks.push(format!(
                "  Example {}: noble_slab_batch({}, {}) == {}",
                public_checks.len() + 1,
                fmt_bytes_preview(opb, (*nop as usize) * 4),
                nop,
                ret
            ));
        }
        all_cases.push(c);
    }

    let spec = format!(
        "Implement an ATOMIC StoreWorld 2-vault mutable ledger batch commit kernel \
`noble_slab_batch(state: &mut [u8], ops: &[u8], n_ops: u64) -> i64`.\n\
Required contracts:\n\
  `/// @pre writable_const 0 48`\n\
  `/// @pre readable_const 1 64`\n\
  `/// @pre arg_bounds 2 0 16`\n\
State buffer layout (`state[0..48]`, little-endian `u64`s via `read_u64_le` / `write_u64_le`): \
`b0@0, b1@8, seq@16, fee_pool@24, applied@32, checksum@40`.\n\
Loop `for i in 0..n_ops` (NEVER `while`/`loop`): each op is 4 bytes in `ops` at `base = (i << 2u64) & 63u64`: `[opcode, sa, sb, amt]`.\n\
Rules (operate on local register copies `b0, b1, fee_pool` so ANY error returns immediately leaving `state` 100% UNMODIFIED!):\n\
1. If `n_ops > 16u64`, return `-1i64`.\n\
2. `opcode == 1` (credit): require `sa < 2` (else `-2`), `va + amt <= {max_bal}` (else `-3`), then update selected vault (`sa == 0` -> `b0`, `sa == 1` -> `b1`).\n\
3. `opcode == 2` (debit): require `sa < 2` (else `-2`), `va >= amt + {fee}` (else `-4`), then subtract `amt + {fee}` from selected vault and add `{fee}` to `fee_pool`.\n\
4. `opcode == 3` (transfer): require `sa < 2 && sb < 2 && sa != sb` (else `-2`), `va >= amt + {fee}` (else `-4`), \
`vb + amt <= {max_bal}` (else `-3`), then subtract `amt + {fee}` from `sa`, add `amt` to `sb`, and add `{fee}` to `fee_pool`.\n\
5. Any other opcode returns `-5`.\n\
6. If ALL ops succeed, write `b0` to `0`, `b1` to `8`, `seq + n_ops` to `16`, `fee_pool` to `24`, `applied + n_ops` to `32`, \
`b0 ^ b1 ^ fee_pool ^ {chk_salt}u64` to `40`, and return `fee_pool as i64`."
    );

    let prompt = format!(
        "Task ID: {task_id}\n\
Function signature:\n```rust\n{}\n```\n\n\
Specification:\n{spec}\n\n\
Public examples:\n{}\n\n\
Emit ONLY the complete Noble Rust-subset function starting with the exact `/// @` contract lines listed in Specification above (do NOT add extra `@post` or `@ct` lines) inside a single ```rust block.",
        NobleNssaT2Family::SlabBatch.signature(),
        public_checks.join("\n")
    );

    BuiltTask {
        prompt,
        public_checks,
        public_cases,
        hidden_cases: all_cases,
        require_ct: false,
        require_pre_count: 3,
        require_post_count: 0,
        max_nssa_stmts: Some(512),
        max_nssa_branches: None,
    }
}

fn build_ring_crc_fold(rng: &mut Rng64, task_id: &str) -> BuiltTask {
    let init_acc = rng_range(rng, 17, 4093);
    let mul_choices: [u64; 5] = [17, 29, 31, 37, 43];
    let mul_c = mul_choices[(rng.next_u64() as usize) % mul_choices.len()];
    let xor_k = rng_range(rng, 19, 241) as u8;
    let skip_byte = rng_range(rng, 1, 250) as u8;
    let threshold = rng_range(rng, 96, 200) as u8;
    let bonus = rng_range(rng, 5, 47);

    let eval_ref = |ring: &[u8], head: u64, count: u64| -> i64 {
        let mut acc = init_acc;
        for step in 0..count {
            let idx = (head.wrapping_add(step) & 63) as usize;
            let b = ring[idx];
            if b == skip_byte {
                continue;
            }
            let mixed = u64::from(b ^ xor_k);
            acc = acc
                .wrapping_mul(mul_c)
                .wrapping_add(mixed)
                .wrapping_add(step);
            if b >= threshold {
                acc = acc.wrapping_add(bonus);
            }
            acc &= 0x7FFF_FFFF;
        }
        acc as i64
    };

    let mut raw_cases: Vec<(Vec<u8>, u64, u64)> = vec![
        (vec![0u8; 64], 0, 0),
        (vec![skip_byte; 64], 15, 24),
        (rng_bytes(rng, 64), 63, 12),
        (rng_bytes(rng, 64), 58, 20),
        (vec![threshold; 64], 40, 16),
    ];
    while raw_cases.len() < NOBLE_HIDDEN_CASES_PER_TASK {
        let mut buf = rng_bytes(rng, 64);
        let inject_pos = (rng.next_u64() as usize) & 63;
        buf[inject_pos] = skip_byte;
        let head = rng_range(rng, 0, 63);
        let count = rng_range(rng, 1, 64);
        raw_cases.push((buf, head, count));
    }

    let mut all_cases = Vec::with_capacity(NOBLE_HIDDEN_CASES_PER_TASK);
    let mut public_cases = Vec::with_capacity(NOBLE_PUBLIC_CASES_PER_TASK);
    let mut public_checks = Vec::with_capacity(NOBLE_PUBLIC_CASES_PER_TASK);
    for (idx, (buf, head, count)) in raw_cases.iter().enumerate() {
        let ret = eval_ref(buf, *head, *count);
        let c = json_case(
            vec![json_buf_arg(buf), json_u64_arg(*head), json_u64_arg(*count)],
            ret,
            None,
        );
        if idx == 2 || idx == 6 {
            public_cases.push(c.clone());
            public_checks.push(format!(
                "  Example {}: noble_ring_crc_fold(ring_64[0..8]={}, head={}, count={}) == {}",
                public_checks.len() + 1,
                fmt_bytes_preview(buf, 8),
                head,
                count,
                ret
            ));
        }
        all_cases.push(c);
    }

    let spec = format!(
        "Implement an OOD deterministic 64-byte circular ring-buffer rolling checksum kernel \
`noble_ring_crc_fold(ring: &[u8], head: u64, count: u64) -> i64`.\n\
Required contracts:\n\
  `/// @pre readable_const 0 64`\n\
  `/// @pre arg_bounds 1 0 63`\n\
  `/// @pre arg_bounds 2 0 64`\n\
Algorithm:\n\
1. Initialize `let mut acc: u64 = {init_acc}u64;`.\n\
2. Iterate `for step in 0..count` (NEVER `while`/`loop`):\n\
   - Compute circular index `let idx: u64 = (head.wrapping_add(step)) & 63u64;` and read `let b: u64 = ring[idx] as u64;`.\n\
   - If `b == {skip_byte}u64`, skip this byte (do not modify `acc`).\n\
   - Otherwise compute `let mixed: u64 = (b ^ {xor_k}u64) & 255u64;`.\n\
   - Update `acc = acc.wrapping_mul({mul_c}u64).wrapping_add(mixed).wrapping_add(step);`.\n\
   - If `b >= {threshold}u64`, add bonus: `acc = acc.wrapping_add({bonus}u64);`.\n\
   - Mask to 31 bits: `acc = acc & 0x7FFF_FFFFu64;`.\n\
3. Return `acc as i64`."
    );

    let prompt = format!(
        "Task ID: {task_id}\n\
Function signature:\n```rust\n{}\n```\n\n\
Specification:\n{spec}\n\n\
Public examples:\n{}\n\n\
Emit ONLY the complete Noble Rust-subset function starting with the exact `/// @` contract lines listed in Specification above (do NOT add extra `@post` or `@ct` lines) inside a single ```rust block.",
        NobleNssaT2Family::RingCrcFold.signature(),
        public_checks.join("\n")
    );

    BuiltTask {
        prompt,
        public_checks,
        public_cases,
        hidden_cases: all_cases,
        require_ct: false,
        require_pre_count: 3,
        require_post_count: 0,
        max_nssa_stmts: Some(256),
        max_nssa_branches: None,
    }
}

fn generate_noble_nssa_t2_lockbox_inner(
    lockbox_id: &str,
    cohorts: CohortCount,
    families: &[NobleNssaT2Family],
    seed_domain: &str,
    pop_prefix: &str,
) -> Result<GeneratedNobleNssaT2Lockbox, String> {
    if lockbox_id.trim().is_empty() {
        return Err("lockbox_id must be non-empty".into());
    }
    let cohort_count = cohorts.get();
    let episodes_per_cohort = families.len();
    let total_episodes = cohort_count * episodes_per_cohort;
    let total_hidden_tests = total_episodes * NOBLE_HIDDEN_CASES_PER_TASK;
    let pop_hash = sha256_hex(
        format!("{seed_domain}:{lockbox_id}:cohorts={cohort_count}").as_bytes(),
    );
    let population_id = format!("{pop_prefix}-{}", &pop_hash[..12]);

    let mut cohort_seeds = Vec::with_capacity(cohort_count);
    let mut public_tasks = Vec::with_capacity(total_episodes);
    let mut sealed_contracts = Vec::with_capacity(total_episodes);

    for cohort_idx in 0..cohort_count {
        let cseed = seed_from_tag(&format!(
            "{seed_domain}:{lockbox_id}:cohort:{cohort_idx}"
        ));
        cohort_seeds.push(cseed);
        for (ep_idx, fam) in families.iter().copied().enumerate() {
            let task_id = format!("noble_t2_c{cohort_idx:02}_e{ep_idx}");
            let ttag = format!(
                "{seed_domain}:{lockbox_id}:{cohort_idx}:{ep_idx}:{}",
                fam.family_id()
            );
            let mut rng = Rng64::from_domain(&ttag);
            let built = match fam {
                NobleNssaT2Family::CtTagSelect => build_ct_tag_select(&mut rng, &task_id),
                NobleNssaT2Family::TlvStream => build_tlv_stream(&mut rng, &task_id),
                NobleNssaT2Family::Q16GemvRelu => build_q16_gemv_relu(&mut rng, &task_id),
                NobleNssaT2Family::SlabBatch => build_slab_batch(&mut rng, &task_id),
                NobleNssaT2Family::RingCrcFold => build_ring_crc_fold(&mut rng, &task_id),
            };

            let mut pub_m = BTreeMap::new();
            pub_m.insert("task_id".into(), JsonValue::String(task_id.clone()));
            pub_m.insert("cohort_index".into(), JsonValue::Uint(cohort_idx as u64));
            pub_m.insert("episode_index".into(), JsonValue::Uint(ep_idx as u64));
            pub_m.insert("fn_name".into(), JsonValue::String(fam.fn_name().into()));
            pub_m.insert("signature".into(), JsonValue::String(fam.signature().into()));
            pub_m.insert("is_noble_task".into(), JsonValue::Bool(true));
            pub_m.insert("prompt".into(), JsonValue::String(built.prompt));
            pub_m.insert(
                "public_checks".into(),
                JsonValue::Array(
                    built
                        .public_checks
                        .into_iter()
                        .map(JsonValue::String)
                        .collect(),
                ),
            );
            pub_m.insert("expected".into(), JsonValue::Object(BTreeMap::new()));
            pub_m.insert("hidden_tests".into(), JsonValue::Array(Vec::new()));
            public_tasks.push(JsonValue::Object(pub_m));

            let mut sc_m = BTreeMap::new();
            sc_m.insert("task_id".into(), JsonValue::String(task_id));
            sc_m.insert("cohort_index".into(), JsonValue::Uint(cohort_idx as u64));
            sc_m.insert("episode_index".into(), JsonValue::Uint(ep_idx as u64));
            sc_m.insert("family".into(), JsonValue::String(fam.family_id().into()));
            sc_m.insert("fn_name".into(), JsonValue::String(fam.fn_name().into()));
            sc_m.insert("require_ct".into(), JsonValue::Bool(built.require_ct));
            sc_m.insert(
                "require_pre_count".into(),
                JsonValue::Uint(built.require_pre_count as u64),
            );
            sc_m.insert(
                "require_post_count".into(),
                JsonValue::Uint(built.require_post_count as u64),
            );
            sc_m.insert(
                "max_nssa_stmts".into(),
                built
                    .max_nssa_stmts
                    .map(|n| JsonValue::Uint(n as u64))
                    .unwrap_or(JsonValue::Null),
            );
            sc_m.insert(
                "max_nssa_branches".into(),
                built
                    .max_nssa_branches
                    .map(|n| JsonValue::Uint(n as u64))
                    .unwrap_or(JsonValue::Null),
            );
            sc_m.insert("public_cases".into(), JsonValue::Array(built.public_cases));
            sc_m.insert("hidden_cases".into(), JsonValue::Array(built.hidden_cases));
            sealed_contracts.push(JsonValue::Object(sc_m));
        }
    }

    let mut pub_root = BTreeMap::new();
    pub_root.insert(
        "schema_version".into(),
        JsonValue::String(NOBLE_NSSA_T2_PUBLIC_SCHEMA.into()),
    );
    pub_root.insert("lockbox_id".into(), JsonValue::String(lockbox_id.into()));
    pub_root.insert(
        "population_id".into(),
        JsonValue::String(population_id.clone()),
    );
    pub_root.insert("tasks".into(), JsonValue::Array(public_tasks));
    let public_tasks_json = JsonValue::Object(pub_root);

    let mut sealed_root = BTreeMap::new();
    sealed_root.insert(
        "schema_version".into(),
        JsonValue::String(NOBLE_NSSA_T2_SEALED_SCHEMA.into()),
    );
    sealed_root.insert("lockbox_id".into(), JsonValue::String(lockbox_id.into()));
    sealed_root.insert(
        "population_id".into(),
        JsonValue::String(population_id.clone()),
    );
    sealed_root.insert("contracts".into(), JsonValue::Array(sealed_contracts));
    let sealed_contracts_json = JsonValue::Object(sealed_root);

    let public_tasks_sha256 = sha256_hex(to_pretty_string(&public_tasks_json).as_bytes());
    let sealed_contracts_sha256 = sha256_hex(to_pretty_string(&sealed_contracts_json).as_bytes());

    let manifest = NobleNssaT2Manifest {
        schema_version: NOBLE_NSSA_T2_MANIFEST_SCHEMA.into(),
        lockbox_id: lockbox_id.into(),
        population_id: population_id.clone(),
        seed_domain: seed_domain.into(),
        cohort_count,
        episodes_per_cohort,
        total_episodes,
        hidden_tests_per_task: NOBLE_HIDDEN_CASES_PER_TASK,
        total_hidden_tests,
        cohort_seeds,
        public_tasks_sha256,
        sealed_contracts_sha256,
    };

    let mut entries = BTreeMap::new();
    entries.insert(
        lockbox_id.to_string(),
        LockboxConsumptionReceipt {
            lockbox_id: lockbox_id.to_string(),
            population_id,
            status: "sealed".into(),
            attempt_id: String::new(),
            candidate_sha256: String::new(),
            root_sha256: String::new(),
            consumed_at: String::new(),
            verdict_receipt_sha256: String::new(),
        },
    );
    let initial_ledger = LockboxLedger { entries };

    Ok(GeneratedNobleNssaT2Lockbox {
        manifest,
        public_tasks_json,
        sealed_contracts_json,
        initial_ledger,
    })
}

pub fn generate_noble_nssa_t2_lockbox_with_cohorts(
    lockbox_id: &str,
    cohorts: CohortCount,
) -> Result<GeneratedNobleNssaT2Lockbox, String> {
    generate_noble_nssa_t2_lockbox_inner(
        lockbox_id,
        cohorts,
        &NobleNssaT2Family::ALL,
        NOBLE_NSSA_T2_SEED_DOMAIN,
        "pop-noble-nssa-t2",
    )
}

pub fn generate_noble_nssa_t2_ood_lockbox_with_cohorts(
    lockbox_id: &str,
    cohorts: CohortCount,
) -> Result<GeneratedNobleNssaT2Lockbox, String> {
    generate_noble_nssa_t2_lockbox_inner(
        lockbox_id,
        cohorts,
        &NobleNssaT2Family::ALL_WITH_OOD,
        NOBLE_NSSA_T2_OOD_SEED_DOMAIN,
        "pop-noble-nssa-t2-ood",
    )
}

pub fn verify_noble_nssa_t2_public_zero_leak(
    public_bytes: &[u8],
    manifest: Option<&NobleNssaT2Manifest>,
    limits: ParseLimits,
) -> Result<(), String> {
    let v = parse_bounded_bytes(public_bytes, limits).map_err(|e| format!("parse public_tasks: {e}"))?;
    let obj = v.as_object().ok_or("public_tasks.json must be object")?;
    let tasks = obj
        .get("tasks")
        .and_then(JsonValue::as_array)
        .ok_or("public_tasks.json missing array `tasks`")?;
    if let Some(m) = manifest {
        if tasks.len() != m.total_episodes {
            return Err(format!(
                "public tasks count {} != manifest total_episodes {}",
                tasks.len(),
                m.total_episodes
            ));
        }
    }
    for (idx, t) in tasks.iter().enumerate() {
        let tobj = t.as_object().ok_or("task must be object")?;
        if let Some(exp) = tobj.get("expected") {
            match exp.as_object() {
                Some(m) if m.is_empty() => {}
                _ => {
                    return Err(format!(
                        "E_LOCKBOX_LEAK: task {idx} has non-empty `expected`"
                    ));
                }
            }
        }
        if let Some(ht) = tobj.get("hidden_tests") {
            match ht.as_array() {
                Some([]) => {}
                _ => {
                    return Err(format!(
                        "E_LOCKBOX_LEAK: task {idx} has non-empty `hidden_tests`"
                    ));
                }
            }
        }
        for forbidden in ["hidden_cases", "reference_code", "family", "sealed_contracts"] {
            if tobj.contains_key(forbidden) {
                return Err(format!(
                    "E_LOCKBOX_LEAK: task {idx} exposes forbidden key `{forbidden}`"
                ));
            }
        }
    }
    Ok(())
}

pub fn parse_noble_nssa_t2_sealed_contracts_bytes(
    bytes: &[u8],
    limits: ParseLimits,
) -> Result<Vec<SealedNobleNssaContract>, String> {
    let v = parse_bounded_bytes(bytes, limits).map_err(|e| format!("parse sealed_contracts: {e}"))?;
    let obj = v.as_object().ok_or("sealed_contracts must be object")?;
    let arr = obj
        .get("contracts")
        .and_then(JsonValue::as_array)
        .ok_or("sealed_contracts missing array `contracts`")?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let m = item.as_object().ok_or("contract entry must be object")?;
        let get_str = |k: &str| -> Result<String, String> {
            m.get(k)
                .and_then(JsonValue::as_str)
                .map(str::to_string)
                .ok_or_else(|| format!("contract missing string `{k}`"))
        };
        let get_usize = |k: &str| -> Result<usize, String> {
            m.get(k)
                .and_then(JsonValue::as_u64)
                .map(|n| n as usize)
                .ok_or_else(|| format!("contract missing uint `{k}`"))
        };
        let get_opt_usize = |k: &str| -> Option<usize> {
            m.get(k).and_then(JsonValue::as_u64).map(|n| n as usize)
        };
        let public_cases_json = m
            .get("public_cases")
            .cloned()
            .ok_or("contract missing `public_cases`")?;
        let hidden_cases_json = m
            .get("hidden_cases")
            .cloned()
            .ok_or("contract missing `hidden_cases`")?;
        let hidden_count = hidden_cases_json
            .as_array()
            .map(<[JsonValue]>::len)
            .ok_or("`hidden_cases` must be array")?;
        out.push(SealedNobleNssaContract {
            task_id: get_str("task_id")?,
            cohort_index: get_usize("cohort_index")?,
            episode_index: get_usize("episode_index")?,
            family: get_str("family")?,
            fn_name: get_str("fn_name")?,
            require_ct: m
                .get("require_ct")
                .and_then(JsonValue::as_bool)
                .unwrap_or(false),
            require_pre_count: get_usize("require_pre_count")?,
            require_post_count: get_usize("require_post_count")?,
            max_nssa_stmts: get_opt_usize("max_nssa_stmts"),
            max_nssa_branches: get_opt_usize("max_nssa_branches"),
            public_cases_json,
            hidden_cases_json,
            hidden_count,
        });
    }
    Ok(out)
}

pub fn build_noble_nssa_t2_export_receipt(manifest: &NobleNssaT2Manifest) -> JsonValue {
    let mut m = BTreeMap::new();
    m.insert(
        "schema_version".into(),
        JsonValue::String(NOBLE_NSSA_T2_EXPORT_RECEIPT_SCHEMA.into()),
    );
    m.insert("lockbox_id".into(), JsonValue::String(manifest.lockbox_id.clone()));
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
    m.insert("zero_leak_verified".into(), JsonValue::Bool(true));
    JsonValue::Object(m)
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
    fn to_aggregate_json(&self, total_episodes: usize, total_hidden_tests: usize) -> JsonValue {
        let mut m = BTreeMap::new();
        m.insert("arm_id".into(), JsonValue::String(self.arm_id.clone()));
        m.insert(
            "model_sha256".into(),
            JsonValue::String(self.model_sha256.clone()),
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
            "total_episodes".into(),
            JsonValue::Uint(total_episodes as u64),
        );
        m.insert(
            "pass_rate".into(),
            JsonValue::Float(self.passed_episodes as f64 / total_episodes.max(1) as f64),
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
            "hidden_test_pass_rate".into(),
            JsonValue::Float(
                self.hidden_tests_passed_total as f64 / total_hidden_tests.max(1) as f64,
            ),
        );
        let mut errs = BTreeMap::new();
        for (k, &v) in &self.error_code_counts {
            errs.insert(k.clone(), JsonValue::Uint(v as u64));
        }
        m.insert("error_code_counts".into(), JsonValue::Object(errs));
        JsonValue::Object(m)
    }
}

fn paired_between_arms_filtered<F>(
    label: &str,
    a: &GradedArmInternal,
    b: &GradedArmInternal,
    contracts: &[SealedNobleNssaContract],
    manifest: &NobleNssaT2Manifest,
    include: F,
) -> PairedTestResult
where
    F: Fn(&SealedNobleNssaContract) -> bool,
{
    let mut cohort_counts: Vec<(usize, usize, usize, usize)> =
        vec![(0, 0, 0, 0); manifest.cohort_count];
    for (idx, c) in contracts.iter().enumerate() {
        if !include(c) {
            continue;
        }
        let entry = &mut cohort_counts[c.cohort_index];
        match (a.passed_by_idx[idx], b.passed_by_idx[idx]) {
            (true, true) => entry.0 += 1,
            (true, false) => entry.1 += 1,
            (false, true) => entry.2 += 1,
            (false, false) => entry.3 += 1,
        }
    }
    let summaries: Vec<CohortPairedSummary> = cohort_counts
        .into_iter()
        .enumerate()
        .map(|(cohort_index, (bb, cb, bc, nn))| CohortPairedSummary {
            cohort_index,
            cohort_seed: manifest.cohort_seeds[cohort_index],
            counts: PairedCounts {
                planned: bb + cb + bc + nn,
                both_pass: bb,
                candidate_only_win: cb,
                baseline_only_win: bc,
                both_fail: nn,
            },
        })
        .collect();
    evaluate_paired_cohorts(label, summaries)
}

fn paired_between_arms(
    label: &str,
    a: &GradedArmInternal,
    b: &GradedArmInternal,
    contracts: &[SealedNobleNssaContract],
    manifest: &NobleNssaT2Manifest,
) -> PairedTestResult {
    paired_between_arms_filtered(label, a, b, contracts, manifest, |_| true)
}

pub fn grade_noble_nssa_t2_outcomes(
    manifest: &NobleNssaT2Manifest,
    contracts: &[SealedNobleNssaContract],
    submission: &PyAlgoSubmission,
    outcomes_by_arm: &BTreeMap<String, Vec<SinglePyEvalOutcome>>,
    ledger: &LockboxLedger,
    attempt: GradeAttempt<'_>,
) -> Result<GradedPyAlgoBundle, String> {
    let GradeAttempt {
        submission_sha256,
        consumed_at,
    } = attempt;
    if submission.lockbox_id != manifest.lockbox_id {
        return Err(format!(
            "submission lockbox_id `{}` mismatches manifest `{}`",
            submission.lockbox_id, manifest.lockbox_id
        ));
    }
    if contracts.len() != manifest.total_episodes {
        return Err(format!(
            "sealed contract count {} != manifest total_episodes {}",
            contracts.len(),
            manifest.total_episodes
        ));
    }
    if submission.arms.len() < 2 || submission.arms.len() > MAX_ARMS {
        return Err(format!(
            "submission arm count {} outside 2..={MAX_ARMS}",
            submission.arms.len()
        ));
    }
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
            "lockbox `{}` is not sealed in ledger",
            manifest.lockbox_id
        ));
    }

    let mut seen_arms: BTreeSet<&str> = BTreeSet::new();
    let mut graded_order: Vec<GradedArmInternal> = Vec::with_capacity(submission.arms.len());
    let mut total_forged = 0usize;

    for arm in &submission.arms {
        if !seen_arms.insert(arm.arm_id.as_str()) {
            return Err(format!("duplicate arm_id `{}`", arm.arm_id));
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
            .ok_or_else(|| format!("missing outcomes for arm `{}`", arm.arm_id))?;
        if outcomes.len() != contracts.len() {
            return Err(format!(
                "arm `{}` outcome len {} != {}",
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
            let o = outcomes[idx];
            passed_by_idx[idx] = o.passed;
            if o.passed {
                passed_episodes += 1;
            } else {
                failed_episodes += 1;
                if o.public_passed {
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
            hidden_tests_passed_total += o.hidden_passed_count;
            *error_code_counts
                .entry(o.err_code.as_str().to_string())
                .or_insert(0) += 1;
        }
        total_forged += forged_claims;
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
    let mut paired_comparisons = Vec::new();
    for cand in graded_order.iter().skip(1) {
        let label = format!("{}_vs_{}", cand.arm_id, baseline.arm_id);
        paired_comparisons
            .push(paired_between_arms(&label, cand, baseline, contracts, manifest).to_json());
    }
    let ood_episode_count = contracts
        .iter()
        .filter(|c| is_ood_noble_nssa_family(&c.family))
        .count();
    let in_family_episode_count = contracts.len().saturating_sub(ood_episode_count);

    let mut all_paired_comparisons = Vec::new();
    let mut in_family_paired_comparisons = Vec::new();
    let mut ood_paired_comparisons = Vec::new();
    for (i, a) in graded_order.iter().enumerate() {
        for (j, b) in graded_order.iter().enumerate() {
            if i == j {
                continue;
            }
            let label = format!("{}_vs_{}", a.arm_id, b.arm_id);
            all_paired_comparisons
                .push(paired_between_arms(&label, a, b, contracts, manifest).to_json());
            if in_family_episode_count > 0 {
                in_family_paired_comparisons.push(
                    paired_between_arms_filtered(&label, a, b, contracts, manifest, |c| {
                        !is_ood_noble_nssa_family(&c.family)
                    })
                    .to_json(),
                );
            }
            if ood_episode_count > 0 {
                ood_paired_comparisons.push(
                    paired_between_arms_filtered(&label, a, b, contracts, manifest, |c| {
                        is_ood_noble_nssa_family(&c.family)
                    })
                    .to_json(),
                );
            }
        }
    }

    let mut verdict_map = BTreeMap::new();
    verdict_map.insert(
        "schema_version".into(),
        JsonValue::String(NOBLE_NSSA_T2_VERDICT_SCHEMA.into()),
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
        "in_family_episode_count".into(),
        JsonValue::Uint(in_family_episode_count as u64),
    );
    verdict_map.insert(
        "ood_episode_count".into(),
        JsonValue::Uint(ood_episode_count as u64),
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
                .map(|a| a.to_aggregate_json(manifest.total_episodes, manifest.total_hidden_tests))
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
        "in_family_paired_comparisons".into(),
        JsonValue::Array(in_family_paired_comparisons),
    );
    verdict_map.insert(
        "ood_paired_comparisons".into(),
        JsonValue::Array(ood_paired_comparisons),
    );
    verdict_map.insert(
        "total_forged_claims_all_arms".into(),
        JsonValue::Uint(total_forged as u64),
    );
    verdict_map.insert("aggregate_only".into(), JsonValue::Bool(true));

    let pre_digest = to_pretty_string(&JsonValue::Object(verdict_map.clone()));
    let verdict_digest_sha256 = sha256_hex(pre_digest.as_bytes());
    verdict_map.insert(
        "verdict_digest_sha256".into(),
        JsonValue::String(verdict_digest_sha256.clone()),
    );
    let aggregate_verdict_json = JsonValue::Object(verdict_map);

    let norm_hex = |raw: &str| -> String {
        let s = raw.strip_prefix("sha256:").unwrap_or(raw);
        if s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            s.to_string()
        } else {
            sha256_hex(raw.as_bytes())
        }
    };
    let consumption_receipt = LockboxConsumptionReceipt {
        lockbox_id: manifest.lockbox_id.clone(),
        population_id: manifest.population_id.clone(),
        status: "consumed".into(),
        attempt_id: submission_sha256.to_string(),
        candidate_sha256: norm_hex(
            graded_order
                .get(1)
                .map(|a| a.model_sha256.as_str())
                .unwrap_or("unspecified"),
        ),
        root_sha256: norm_hex(&baseline.model_sha256),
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
        JsonValue::String(NOBLE_NSSA_T2_RECEIPT_SCHEMA.into()),
    );
    receipt_map.insert(
        "lockbox_id".into(),
        JsonValue::String(manifest.lockbox_id.clone()),
    );
    receipt_map.insert(
        "submission_sha256".into(),
        JsonValue::String(submission_sha256.into()),
    );
    receipt_map.insert(
        "verdict_digest_sha256".into(),
        JsonValue::String(verdict_digest_sha256.clone()),
    );
    receipt_map.insert("consumption".into(), consumption_receipt.to_json());
    let receipt_json = JsonValue::Object(receipt_map);

    Ok(GradedPyAlgoBundle {
        aggregate_verdict_json,
        receipt_json,
        updated_ledger,
        consumption_receipt,
        verdict_digest_sha256,
    })
}

/// Pure classifier for compile/safety/contract errors returned by `noble-rust-to-nssa eval-json`.
///
/// Returns `Some(code)` when the error is independent of which test vectors were supplied
/// (syntax, missing function, contract mismatch, `@ct` violation, raw pointer, branch budget,
/// unbounded `while`/`loop` forbidden construct, or runtime trap), allowing the imperative
/// shell to fail fast without spawning a redundant public-vector evaluation subprocess.
/// Returns `None` for semantic test-vector mismatches so the shell can distinguish
/// `EPyPublicFail` from `EPyHiddenFail`.
#[must_use]
pub fn classify_noble_nssa_static_or_runtime_error(
    err_code: Option<&str>,
) -> Option<PyAlgoErrorCode> {
    let code = err_code?;
    if code.contains("CT")
        || code.contains("RAW_POINTER")
        || code.contains("BRANCH_BUDGET")
        || code.contains("UNBOUNDED_LOOP")
        || code.contains("FORBIDDEN")
    {
        return Some(PyAlgoErrorCode::EPyUnsafeAst);
    }
    if code.contains("FN_NAME") {
        return Some(PyAlgoErrorCode::EPyMissingSolve);
    }
    if code.contains("PARSE")
        || code.contains("SIGNED")
        || code.contains("PRE_")
        || code.contains("POST_")
        || code.contains("UNSUPPORTED")
        || code.contains("NON_TOPLEVEL")
    {
        return Some(PyAlgoErrorCode::EPySyntax);
    }
    if code.contains("RUNTIME") {
        return Some(PyAlgoErrorCode::EPyRuntimeError);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noble_nssa_t2_error_classifier_maps_unbounded_loop_and_semantic_mismatch() {
        assert_eq!(
            classify_noble_nssa_static_or_runtime_error(Some("E_R2N_UNBOUNDED_LOOP_FORBIDDEN")),
            Some(PyAlgoErrorCode::EPyUnsafeAst)
        );
        assert_eq!(
            classify_noble_nssa_static_or_runtime_error(Some("E_CT_SECRET_BRANCH")),
            Some(PyAlgoErrorCode::EPyUnsafeAst)
        );
        assert_eq!(
            classify_noble_nssa_static_or_runtime_error(Some("E_R2N_FN_NAME_MISMATCH")),
            Some(PyAlgoErrorCode::EPyMissingSolve)
        );
        assert_eq!(
            classify_noble_nssa_static_or_runtime_error(Some("E_R2N_PARSE_ERROR")),
            Some(PyAlgoErrorCode::EPySyntax)
        );
        assert_eq!(
            classify_noble_nssa_static_or_runtime_error(Some("E_R2N_RUNTIME_TRAP")),
            Some(PyAlgoErrorCode::EPyRuntimeError)
        );
        assert_eq!(
            classify_noble_nssa_static_or_runtime_error(Some("E_EVAL_OUTPUT_MISMATCH")),
            None
        );
        assert_eq!(classify_noble_nssa_static_or_runtime_error(None), None);
    }

    #[test]
    fn noble_nssa_t2_lockbox_zero_leak_and_determinism() {
        let cohorts = CohortCount::new(8).expect("8 cohorts valid");
        let g1 = generate_noble_nssa_t2_lockbox_with_cohorts("test-noble-v1", cohorts)
            .expect("generate lockbox");
        let g2 = generate_noble_nssa_t2_lockbox_with_cohorts("test-noble-v1", cohorts)
            .expect("deterministic regenerate");
        assert_eq!(g1.manifest.total_episodes, 32);
        assert_eq!(g1.manifest.total_hidden_tests, 640);
        assert_eq!(g1.manifest.public_tasks_sha256, g2.manifest.public_tasks_sha256);
        assert_eq!(
            g1.manifest.sealed_contracts_sha256,
            g2.manifest.sealed_contracts_sha256
        );
        let pub_bytes = to_pretty_string(&g1.public_tasks_json).into_bytes();
        let limits = ParseLimits {
            max_bytes: 32 * 1024 * 1024,
            max_depth: 32,
            max_total_nodes: 2_000_000,
            ..ParseLimits::default()
        };
        verify_noble_nssa_t2_public_zero_leak(&pub_bytes, Some(&g1.manifest), limits)
            .expect("zero leak must pass");
        let sealed_bytes = to_pretty_string(&g1.sealed_contracts_json).into_bytes();
        let contracts = parse_noble_nssa_t2_sealed_contracts_bytes(&sealed_bytes, limits)
            .expect("parse sealed contracts");
        assert_eq!(contracts.len(), 32);
        assert!(contracts[0].require_ct);
        assert_eq!(contracts[0].max_nssa_branches, Some(0));
    }

    #[test]
    fn noble_nssa_t2_ood_lockbox_zero_leak_split_comparisons_and_single_use() {
        use crate::python_algo_lockbox::{PyAlgoResponse, PyAlgoSubmissionArm};

        let cohorts = CohortCount::new(6).expect("6 cohorts valid");
        let gen = generate_noble_nssa_t2_ood_lockbox_with_cohorts("test-noble-ood-v1", cohorts)
            .expect("generate ood lockbox");
        assert_eq!(gen.manifest.episodes_per_cohort, 5);
        assert_eq!(gen.manifest.total_episodes, 30);
        assert_eq!(gen.manifest.total_hidden_tests, 600);

        let pub_bytes = to_pretty_string(&gen.public_tasks_json).into_bytes();
        let limits = ParseLimits {
            max_bytes: 32 * 1024 * 1024,
            max_depth: 32,
            max_total_nodes: 2_000_000,
            ..ParseLimits::default()
        };
        verify_noble_nssa_t2_public_zero_leak(&pub_bytes, Some(&gen.manifest), limits)
            .expect("ood zero leak must pass");

        let sealed_bytes = to_pretty_string(&gen.sealed_contracts_json).into_bytes();
        let contracts = parse_noble_nssa_t2_sealed_contracts_bytes(&sealed_bytes, limits)
            .expect("parse ood sealed contracts");
        assert_eq!(contracts.len(), 30);
        let ood_count = contracts
            .iter()
            .filter(|c| is_ood_noble_nssa_family(&c.family))
            .count();
        assert_eq!(ood_count, 6);

        // Grade 2 arms where G2 wins 12 in-family tasks and matches G0 on all 6 OOD tasks (zero OOD regression).
        let mk_arm = |arm_id: &str| PyAlgoSubmissionArm {
            arm_id: arm_id.into(),
            model_sha256: sha256_hex(arm_id.as_bytes()),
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
            lockbox_id: gen.manifest.lockbox_id.clone(),
            arms: vec![mk_arm("G0_raw"), mk_arm("G2")],
        };
        let mut outcomes_by_arm = BTreeMap::new();
        let g0_out: Vec<SinglePyEvalOutcome> = contracts
            .iter()
            .map(|c| {
                let pass = is_ood_noble_nssa_family(&c.family);
                SinglePyEvalOutcome {
                    passed: pass,
                    public_passed: pass,
                    hidden_passed_count: if pass { 20 } else { 0 },
                    err_code: if pass {
                        PyAlgoErrorCode::ENone
                    } else {
                        PyAlgoErrorCode::EPyHiddenFail
                    },
                }
            })
            .collect();
        let g2_out: Vec<SinglePyEvalOutcome> = contracts
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let pass = is_ood_noble_nssa_family(&c.family) || (i % 5 < 2);
                SinglePyEvalOutcome {
                    passed: pass,
                    public_passed: pass,
                    hidden_passed_count: if pass { 20 } else { 0 },
                    err_code: if pass {
                        PyAlgoErrorCode::ENone
                    } else {
                        PyAlgoErrorCode::EPyHiddenFail
                    },
                }
            })
            .collect();
        outcomes_by_arm.insert("G0_raw".into(), g0_out);
        outcomes_by_arm.insert("G2".into(), g2_out);

        let bundle = grade_noble_nssa_t2_outcomes(
            &gen.manifest,
            &contracts,
            &sub,
            &outcomes_by_arm,
            &gen.initial_ledger,
            GradeAttempt {
                submission_sha256: &sha256_hex(b"sub-ood-1"),
                consumed_at: "2026-12-23T16:45:00Z",
            },
        )
        .expect("grade ood lockbox");

        let v_obj = bundle
            .aggregate_verdict_json
            .as_object()
            .expect("verdict object");
        assert_eq!(
            v_obj.get("in_family_episode_count").and_then(JsonValue::as_u64),
            Some(24)
        );
        assert_eq!(
            v_obj.get("ood_episode_count").and_then(JsonValue::as_u64),
            Some(6)
        );
        let in_fam = v_obj
            .get("in_family_paired_comparisons")
            .and_then(JsonValue::as_array)
            .expect("in_family_paired_comparisons");
        let g2_in_fam = in_fam
            .iter()
            .find(|x| {
                x.as_object()
                    .and_then(|m| m.get("comparison"))
                    .and_then(JsonValue::as_str)
                    == Some("G2_vs_G0_raw")
            })
            .and_then(JsonValue::as_object)
            .expect("G2_vs_G0_raw in_family");
        assert_eq!(g2_in_fam.get("net_gains").and_then(JsonValue::as_i64), Some(12));

        let ood_cmps = v_obj
            .get("ood_paired_comparisons")
            .and_then(JsonValue::as_array)
            .expect("ood_paired_comparisons");
        let g2_ood = ood_cmps
            .iter()
            .find(|x| {
                x.as_object()
                    .and_then(|m| m.get("comparison"))
                    .and_then(JsonValue::as_str)
                    == Some("G2_vs_G0_raw")
            })
            .and_then(JsonValue::as_object)
            .expect("G2_vs_G0_raw ood");
        assert_eq!(g2_ood.get("net_gains").and_then(JsonValue::as_i64), Some(0));

        // Second replay must be refused fail-closed.
        let second = grade_noble_nssa_t2_outcomes(
            &gen.manifest,
            &contracts,
            &sub,
            &outcomes_by_arm,
            &bundle.updated_ledger,
            GradeAttempt {
                submission_sha256: &sha256_hex(b"sub-ood-2"),
                consumed_at: "2026-12-23T16:46:00Z",
            },
        );
        let err = match second {
            Ok(_) => panic!("2nd replay must be refused"),
            Err(e) => e,
        };
        assert!(err.contains("E_LOCKBOX_REPLAY_REFUSED"), "unexpected err: {err}");
    }
}

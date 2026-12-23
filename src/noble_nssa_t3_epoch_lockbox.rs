#![forbid(unsafe_code)]

//! Multi-epoch single-use blind external Tier-3+ Noble v3 lockbox
//! (`envlab-noble-nssa-t3-epoch-lockbox-v1`) for Open-Ended Cross-Run RSI.
//!
//! Pure Rust functional core, zero external dependencies, `#![forbid(unsafe_code)]`.
//! Produces [`GeneratedNobleNssaT2Lockbox`] so sealing, zero-leak public export,
//! parallel `noble-rust-to-nssa eval-batch` grading, split in-family/OOD aggregate
//! paired comparisons, and single-use `E_LOCKBOX_REPLAY_REFUSED` all share the
//! exact audited Noble NSSA grading machinery.
//!
//! Key invariants:
//! - **Epoch-Salted Independent Cryptographic Seed Domain:**
//!   `seed_domain = "envlab_noble_nssa_t3_epoch_lockbox_v1:epoch={epoch}"` so every
//!   cross-run RSI epoch (`epoch: u32`, `0..=65535`) yields a mathematically disjoint,
//!   single-use blind external evaluation bank.
//! - **5 Brand-New Tier-3+ Noble v3 Systems Kernel Families (4 in-family + 1 unseen OOD):**
//!   1. `noble_t3_ct_hmac_pad` (`@ct`, `max_nssa_branches = Some(0)`): 2-pass constant-time
//!      ipad/opad keyed fold + masked branchless digest verification.
//!   2. `noble_t3_rle_frame_decode`: atomic run-length wire frame decoder into `&mut [u8]`
//!      with bounds checks and rollback-on-error semantics.
//!   3. `noble_t3_q16_iir_filter`: fixed-point Q8.8 2-tap leaky IIR filter with deadband
//!      and saturation clamping.
//!   4. `noble_t3_wal_ring_commit`: atomic 8-slot circular WAL ring commit on `&mut [u8]`
//!      with monotonic sequence check, CRC update, and zero partial writes on error.
//!   5. `noble_t3_ood_merkle_leaf_fold` (**OOD 5th family**): 3-level binary Merkle tree
//!      fold over 8 x 8-byte leaves with salted pair mixing.

use crate::json::{to_pretty_string, JsonValue};
use crate::noble_nssa_t2_lockbox::{
    GeneratedNobleNssaT2Lockbox, NobleNssaT2Manifest, NOBLE_HIDDEN_CASES_PER_TASK,
    NOBLE_NSSA_T2_MANIFEST_SCHEMA, NOBLE_NSSA_T2_PUBLIC_SCHEMA, NOBLE_NSSA_T2_SEALED_SCHEMA,
    NOBLE_PUBLIC_CASES_PER_TASK,
};
use crate::python_algo_tiered::{CohortCount, Rng64};
use crate::rsi::{LockboxConsumptionReceipt, LockboxLedger};
use crate::sha256::sha256_hex;
use std::collections::BTreeMap;

pub const NOBLE_NSSA_T3_EPOCH_LOCKBOX_ID: &str = "envlab-noble-nssa-t3-epoch-lockbox-v1";
pub const NOBLE_NSSA_T3_EPOCH_SEED_DOMAIN: &str = "envlab_noble_nssa_t3_epoch_lockbox_v1";
pub const MAX_EPOCH_INDEX: u32 = 65_535;

pub const FAMILY_NOBLE_T3_CT_HMAC: &str = "envlab_noble_t3_ct_hmac_pad";
pub const FAMILY_NOBLE_T3_RLE_DECODE: &str = "envlab_noble_t3_rle_frame_decode";
pub const FAMILY_NOBLE_T3_Q16_IIR: &str = "envlab_noble_t3_q16_iir_filter";
pub const FAMILY_NOBLE_T3_WAL_RING: &str = "envlab_noble_t3_wal_ring_commit";
pub const FAMILY_NOBLE_T3_OOD_MERKLE: &str = "envlab_noble_t3_ood_merkle_leaf_fold";

pub const ALL_NOBLE_T3_EPOCH_FAMILIES: [&str; 5] = [
    FAMILY_NOBLE_T3_CT_HMAC,
    FAMILY_NOBLE_T3_RLE_DECODE,
    FAMILY_NOBLE_T3_Q16_IIR,
    FAMILY_NOBLE_T3_WAL_RING,
    FAMILY_NOBLE_T3_OOD_MERKLE,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EpochIndex(u32);

impl EpochIndex {
    pub fn new(raw: u32) -> Result<Self, String> {
        if raw > MAX_EPOCH_INDEX {
            return Err(format!("epoch {raw} exceeds maximum {MAX_EPOCH_INDEX}"));
        }
        Ok(Self(raw))
    }

    pub fn parse(raw: &str) -> Result<Self, String> {
        let v: u32 = raw
            .parse()
            .map_err(|_| format!("invalid `--epoch` value `{raw}` (expected 0..={MAX_EPOCH_INDEX})"))?;
        Self::new(v)
    }

    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NobleNssaT3Family {
    CtHmacPad,
    RleFrameDecode,
    Q16IirFilter,
    WalRingCommit,
    OodMerkleLeafFold,
}

impl NobleNssaT3Family {
    pub const ALL: [Self; 5] = [
        Self::CtHmacPad,
        Self::RleFrameDecode,
        Self::Q16IirFilter,
        Self::WalRingCommit,
        Self::OodMerkleLeafFold,
    ];

    #[must_use]
    pub const fn is_ood(self) -> bool {
        match self {
            Self::CtHmacPad
            | Self::RleFrameDecode
            | Self::Q16IirFilter
            | Self::WalRingCommit => false,
            Self::OodMerkleLeafFold => true,
        }
    }

    #[must_use]
    pub const fn family_id(self) -> &'static str {
        match self {
            Self::CtHmacPad => FAMILY_NOBLE_T3_CT_HMAC,
            Self::RleFrameDecode => FAMILY_NOBLE_T3_RLE_DECODE,
            Self::Q16IirFilter => FAMILY_NOBLE_T3_Q16_IIR,
            Self::WalRingCommit => FAMILY_NOBLE_T3_WAL_RING,
            Self::OodMerkleLeafFold => FAMILY_NOBLE_T3_OOD_MERKLE,
        }
    }

    #[must_use]
    pub const fn fn_name(self) -> &'static str {
        match self {
            Self::CtHmacPad => "noble_t3_ct_hmac_pad",
            Self::RleFrameDecode => "noble_t3_rle_frame_decode",
            Self::Q16IirFilter => "noble_t3_q16_iir_filter",
            Self::WalRingCommit => "noble_t3_wal_ring_commit",
            Self::OodMerkleLeafFold => "noble_t3_ood_merkle_leaf_fold",
        }
    }

    #[must_use]
    pub const fn signature(self) -> &'static str {
        match self {
            Self::CtHmacPad => {
                "pub fn noble_t3_ct_hmac_pad(key: &[u8], msg: &[u8], len: u64, expected_mac: u64) -> i64"
            }
            Self::RleFrameDecode => {
                "pub fn noble_t3_rle_frame_decode(out: &mut [u8], frame: &[u8], n_pairs: u64) -> i64"
            }
            Self::Q16IirFilter => {
                "pub fn noble_t3_q16_iir_filter(samples: &[u8], len: u64, alpha_q8: i64, beta_q8: i64) -> i64"
            }
            Self::WalRingCommit => {
                "pub fn noble_t3_wal_ring_commit(ring: &mut [u8], entries: &[u8], n_entries: u64) -> i64"
            }
            Self::OodMerkleLeafFold => {
                "pub fn noble_t3_ood_merkle_leaf_fold(leaves: &[u8], salt: u64) -> i64"
            }
        }
    }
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

fn read_le_u64(buf: &[u8], off: usize) -> u64 {
    let mut arr = [0u8; 8];
    arr.copy_from_slice(&buf[off..off + 8]);
    u64::from_le_bytes(arr)
}

fn write_le_u64(buf: &mut [u8], off: usize, v: u64) {
    buf[off..off + 8].copy_from_slice(&v.to_le_bytes());
}

struct BuiltT3Task {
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

fn build_ct_hmac_pad(rng: &mut Rng64, task_id: &str) -> BuiltT3Task {
    let iv_in = rng_range(rng, 0x1003, 0x7FFF);
    let iv_out = rng_range(rng, 0x8005, 0xFFFF);
    let ipad = rng_range(rng, 0x21, 0x7E);
    let opad = rng_range(rng, 0x81, 0xEE);
    let mul_k = (rng_range(rng, 3, 251) << 1) | 1;
    let tag_mask = 0xFF_FFFFu64;
    let ok_val = rng_range(rng, 100, 4999);
    let err_val = rng_range(rng, 5000, 9999);

    let compute_mac = |key: &[u8], msg: &[u8], len: u64| -> u64 {
        let mut inner = iv_in;
        for i in 0..32usize {
            let active = if (i as u64) < len { 1u64 } else { 0u64 };
            let m = 0u64.wrapping_sub(active);
            let kb = u64::from(key[i]) ^ ipad;
            let mb = u64::from(msg[i]) & m;
            let mixed = (kb ^ mb).wrapping_mul(mul_k);
            let next_inner = inner.rotate_left(5).wrapping_add(mixed);
            inner = (next_inner & m) | (inner & !m);
        }
        let mut outer = iv_out ^ (inner & tag_mask);
        for &kbyte in key.iter().take(16usize) {
            let kb = u64::from(kbyte) ^ opad;
            outer = outer
                .rotate_left(3)
                .wrapping_add(kb.wrapping_mul(mul_k))
                .wrapping_add(inner & 0xFF);
        }
        outer & tag_mask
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
        let true_mac = compute_mac(&key, &msg, len);
        let exp_mac = if idx % 2 == 0 {
            true_mac | (rng_range(rng, 0, 15) << 28)
        } else {
            true_mac ^ (1u64 << (idx % 20))
        };
        let ret = if true_mac == (exp_mac & tag_mask) {
            ok_val as i64
        } else {
            err_val as i64
        };
        let c = json_case(
            vec![
                json_buf_arg(&key),
                json_buf_arg(&msg),
                json_u64_arg(len),
                json_u64_arg(exp_mac),
            ],
            ret,
            None,
        );
        if idx < NOBLE_PUBLIC_CASES_PER_TASK {
            public_cases.push(c.clone());
            public_checks.push(format!(
                "  Example {}: noble_t3_ct_hmac_pad(key[0..4]={}, msg[0..4]={}, len={}, expected_mac={}) == {}",
                idx + 1,
                fmt_bytes_preview(&key, 4),
                fmt_bytes_preview(&msg, 4),
                len,
                exp_mac,
                ret
            ));
        }
        all_cases.push(c);
    }

    let spec = format!(
        "Implement a CONSTANT-TIME (`/// @ct`, ZERO secret-dependent branches!) 2-pass HMAC-style padded keyed fold \
`noble_t3_ct_hmac_pad(key: &[u8], msg: &[u8], len: u64, expected_mac: u64) -> i64`.\n\
Required contracts:\n\
  `/// @ct`\n\
  `/// @pre readable_const 0 32`\n\
  `/// @pre readable_const 1 32`\n\
  `/// @pre arg_bounds 2 0 32`\n\
Algorithm (MUST have 0 conditional branches inside the function body; use branchless bitmasks!):\n\
1. Inner pass: `let mut inner: u64 = {iv_in}u64;`.\n\
   Loop `for i in 0u64..32u64` (fixed 32 iterations, NEVER `while`/`loop`):\n\
   - Branchless active mask: `let active: u64 = (i < len) as u64; let m: u64 = 0u64.wrapping_sub(active);`.\n\
   - `let kb: u64 = (key[i] as u64) ^ {ipad}u64;` and `let mb: u64 = (msg[i] as u64) & m;`.\n\
   - `let mixed: u64 = (kb ^ mb).wrapping_mul({mul_k}u64);`.\n\
   - `let rot_in: u64 = (inner << 5u64) | (inner >> 59u64);`.\n\
   - `let next_inner: u64 = rot_in.wrapping_add(mixed);`.\n\
   - `inner = (next_inner & m) | (inner & (!m));`.\n\
2. Outer pass: `let mut outer: u64 = {iv_out}u64 ^ (inner & 0xFFFFFFu64);`.\n\
   Loop `for i in 0u64..16u64`:\n\
   - `let kb: u64 = (key[i] as u64) ^ {opad}u64;`.\n\
   - `let rot_out: u64 = (outer << 3u64) | (outer >> 61u64);`.\n\
   - `outer = rot_out.wrapping_add(kb.wrapping_mul({mul_k}u64)).wrapping_add(inner & 255u64);`.\n\
3. Tag verify (branchless): `let mac: u64 = outer & 0xFFFFFFu64; let diff: u64 = mac ^ (expected_mac & 0xFFFFFFu64);`.\n\
   Compute `let eq_mask: u64 = 0u64.wrapping_sub((diff == 0u64) as u64);` and return `((({ok_val}u64 & eq_mask) | ({err_val}u64 & (!eq_mask))) as i64)`."
    );

    let prompt = format!(
        "Task ID: {task_id}\n\
Function signature:\n```rust\n{}\n```\n\n\
Specification:\n{spec}\n\n\
Public examples:\n{}\n\n\
Emit ONLY the complete Noble Rust-subset function starting with the exact `/// @` contract lines listed in Specification above inside a single ```rust block.",
        NobleNssaT3Family::CtHmacPad.signature(),
        public_checks.join("\n")
    );

    BuiltT3Task {
        prompt,
        public_checks,
        public_cases,
        hidden_cases: all_cases,
        require_ct: true,
        require_pre_count: 3,
        require_post_count: 0,
        max_nssa_stmts: Some(512),
        max_nssa_branches: Some(0),
    }
}

fn build_rle_frame_decode(rng: &mut Rng64, task_id: &str) -> BuiltT3Task {
    let max_run = rng_range(rng, 4, 8);
    let xor_mask = rng_range(rng, 11, 243) as u8;
    let chk_mul = [7u64, 13, 19, 23][(rng.next_u64() as usize) % 4];
    let chk_salt = rng_range(rng, 31, 4091);

    let eval_ref = |init_out: &[u8], frame: &[u8], n_pairs: u64| -> (i64, Vec<u8>) {
        let orig = init_out.to_vec();
        if n_pairs > 16 {
            return (-1, orig);
        }
        let mut total_len: u64 = 0;
        for i in 0..(n_pairs as usize) {
            let run = u64::from(frame[i * 2]);
            if run == 0 || run > max_run {
                return (-2, orig);
            }
            total_len += run;
            if total_len > 64 {
                return (-3, orig);
            }
        }
        let mut out = init_out.to_vec();
        let mut pos = 0usize;
        let mut chk = chk_salt;
        for i in 0..(n_pairs as usize) {
            let run = frame[i * 2] as usize;
            let val = frame[i * 2 + 1] ^ xor_mask;
            for _ in 0..run {
                out[pos] = val;
                chk = chk
                    .wrapping_mul(chk_mul)
                    .wrapping_add(u64::from(val))
                    .wrapping_add(pos as u64)
                    & 0x7FFF_FFFF;
                pos += 1;
            }
        }
        (chk as i64, out)
    };

    let mut raw_cases: Vec<(Vec<u8>, Vec<u8>, u64)> = Vec::with_capacity(NOBLE_HIDDEN_CASES_PER_TASK);
    for idx in 0..NOBLE_HIDDEN_CASES_PER_TASK {
        let out_init = rng_bytes(rng, 64);
        let mut frame = vec![0u8; 32];
        let n_pairs = match idx {
            0 => 0,
            1 => 4,
            2 => 17, // exceeds n_pairs > 16 -> -1 (if bounded by arg_bounds 16, keep <= 16!)
            _ => rng_range(rng, 1, 12),
        };
        let n_pairs_clamped = if n_pairs > 16 { 16 } else { n_pairs };
        let mut rem = 64u64;
        for p in 0..(n_pairs_clamped as usize) {
            let run = if idx == 2 && p == 1 {
                0u8 // triggers -2
            } else if idx == 3 && p == 0 {
                (max_run + 1) as u8 // triggers -2
            } else if idx == 4 {
                max_run as u8 // force overflow on high n_pairs if needed
            } else {
                let cap = max_run.min(rem.max(1));
                rng_range(rng, 1, cap) as u8
            };
            frame[p * 2] = run;
            frame[p * 2 + 1] = (rng.next_u64() & 0xFF) as u8;
            rem = rem.saturating_sub(u64::from(run));
        }
        let np_final = if idx == 4 {
            // guarantee > 64 bytes decoded
            let np = (64 / max_run) + 1;
            let np_c = np.min(16);
            for p in 0..(np_c as usize) {
                frame[p * 2] = max_run as u8;
            }
            np_c
        } else {
            n_pairs_clamped
        };
        raw_cases.push((out_init, frame, np_final));
    }

    let mut all_cases = Vec::with_capacity(NOBLE_HIDDEN_CASES_PER_TASK);
    let mut public_cases = Vec::with_capacity(NOBLE_PUBLIC_CASES_PER_TASK);
    let mut public_checks = Vec::with_capacity(NOBLE_PUBLIC_CASES_PER_TASK);
    for (idx, (out_init, frame, np)) in raw_cases.iter().enumerate() {
        let (ret, exp_out) = eval_ref(out_init, frame, *np);
        let c = json_case(
            vec![json_buf_arg(out_init), json_buf_arg(frame), json_u64_arg(*np)],
            ret,
            Some(&exp_out),
        );
        if idx == 1 || idx == 5 {
            public_cases.push(c.clone());
            public_checks.push(format!(
                "  Example {}: noble_t3_rle_frame_decode(out_64, frame[0..8]={}, n_pairs={}) == {}",
                public_checks.len() + 1,
                fmt_bytes_preview(frame, 8),
                np,
                ret
            ));
        }
        all_cases.push(c);
    }

    let spec = format!(
        "Implement an ATOMIC 2-pass RLE wire-frame decoder \
`noble_t3_rle_frame_decode(out: &mut [u8], frame: &[u8], n_pairs: u64) -> i64`.\n\
Required contracts:\n\
  `/// @pre writable_const 0 64`\n\
  `/// @pre readable_const 1 32`\n\
  `/// @pre arg_bounds 2 0 16`\n\
Format: `frame` holds `n_pairs` pairs of `[run_len, raw_byte]` at offsets `2*i` and `2*i + 1`.\n\
Rules (validate EVERYTHING in Pass 1 BEFORE modifying `out` so ANY error leaves `out` 100% UNMODIFIED!):\n\
1. Pass 1 (`for i in 0u64..n_pairs`, NEVER `while`/`loop`):\n\
   - Read `let run: u64 = frame[(i << 1u64) & 31u64] as u64;`.\n\
   - If `run == 0u64 || run > {max_run}u64`, return `-2i64`.\n\
   - Add `total_len += run`; if `total_len > 64u64`, return `-3i64`.\n\
2. Pass 2 (all pairs valid): initialize `let mut pos: u64 = 0u64;` and `let mut chk: u64 = {chk_salt}u64;`.\n\
   For `i in 0u64..n_pairs`:\n\
   - `let run: u64 = frame[(i << 1u64) & 31u64] as u64;`.\n\
   - `let val: u64 = (frame[((i << 1u64) + 1u64) & 31u64] as u64) ^ {xor_mask}u64;`.\n\
   - Loop `for _k in 0u64..run`: write `out[pos & 63u64] = (val & 255u64) as u8;`, update\n\
     `chk = (chk.wrapping_mul({chk_mul}u64).wrapping_add(val & 255u64).wrapping_add(pos)) & 0x7FFF_FFFFu64;`,\n\
     and increment `pos += 1u64`.\n\
3. Return `chk as i64`."
    );

    let prompt = format!(
        "Task ID: {task_id}\n\
Function signature:\n```rust\n{}\n```\n\n\
Specification:\n{spec}\n\n\
Public examples:\n{}\n\n\
Emit ONLY the complete Noble Rust-subset function starting with the exact `/// @` contract lines listed in Specification above inside a single ```rust block.",
        NobleNssaT3Family::RleFrameDecode.signature(),
        public_checks.join("\n")
    );

    BuiltT3Task {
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

fn build_q16_iir_filter(rng: &mut Rng64, task_id: &str) -> BuiltT3Task {
    let bias = rng_range(rng, 100, 140) as i64;
    let deadband = rng_range(rng, 4, 20) as i64;
    let clamp_lo = -(rng_range(rng, 600, 1800) as i64);
    let clamp_hi = rng_range(rng, 600, 1800) as i64;

    let eval_ref = |samples: &[u8], len: u64, alpha_q8: i64, beta_q8: i64| -> i64 {
        let mut y_prev: i64 = 0;
        let mut x_prev: i64 = 0;
        let mut energy: i64 = 0;
        for i in 0..(len as usize) {
            let raw = i64::from(samples[i & 63]) - bias;
            let x = if raw > -deadband && raw < deadband {
                0
            } else {
                raw
            };
            let acc = (alpha_q8 * x + beta_q8 * y_prev + 64 * (x - x_prev)) >> 8;
            let y = if acc < clamp_lo {
                clamp_lo
            } else if acc > clamp_hi {
                clamp_hi
            } else {
                acc
            };
            let abs_y = if y < 0 { -y } else { y };
            energy += abs_y;
            x_prev = x;
            y_prev = y;
        }
        (y_prev << 16) + (energy & 0xFFFF)
    };

    let mut all_cases = Vec::with_capacity(NOBLE_HIDDEN_CASES_PER_TASK);
    let mut public_cases = Vec::with_capacity(NOBLE_PUBLIC_CASES_PER_TASK);
    let mut public_checks = Vec::with_capacity(NOBLE_PUBLIC_CASES_PER_TASK);
    for idx in 0..NOBLE_HIDDEN_CASES_PER_TASK {
        let samples = if idx == 0 {
            vec![bias as u8; 64]
        } else if idx == 1 {
            vec![255u8; 64]
        } else {
            rng_bytes(rng, 64)
        };
        let len = if idx == 0 {
            0
        } else if idx == 1 {
            32
        } else {
            rng_range(rng, 1, 64)
        };
        let alpha_q8 = rng_range(rng, 32, 224) as i64;
        let beta_q8 = rng_range(rng, 16, 192) as i64;
        let ret = eval_ref(&samples, len, alpha_q8, beta_q8);
        let c = json_case(
            vec![
                json_buf_arg(&samples),
                json_u64_arg(len),
                json_i64_arg(alpha_q8),
                json_i64_arg(beta_q8),
            ],
            ret,
            None,
        );
        if idx == 2 || idx == 5 {
            public_cases.push(c.clone());
            public_checks.push(format!(
                "  Example {}: noble_t3_q16_iir_filter(samples[0..6]={}, len={}, alpha_q8={}, beta_q8={}) == {}",
                public_checks.len() + 1,
                fmt_bytes_preview(&samples, 6),
                len,
                alpha_q8,
                beta_q8,
                ret
            ));
        }
        all_cases.push(c);
    }

    let spec = format!(
        "Implement a fixed-point Q8.8 stateful 2-tap IIR/derivative filter \
`noble_t3_q16_iir_filter(samples: &[u8], len: u64, alpha_q8: i64, beta_q8: i64) -> i64`.\n\
Required contracts:\n\
  `/// @pre readable_const 0 64`\n\
  `/// @pre arg_bounds 1 0 64`\n\
  `/// @pre arg_bounds 2 0 256`\n\
  `/// @pre arg_bounds 3 0 256`\n\
Algorithm:\n\
1. Initialize `let mut y_prev: i64 = 0i64; let mut x_prev: i64 = 0i64; let mut energy: i64 = 0i64;`.\n\
2. Loop `for i in 0u64..len` (NEVER `while`/`loop`):\n\
   - `let raw: i64 = (samples[i & 63u64] as i64) - {bias}i64;`.\n\
   - Deadband: `let x: i64 = if raw > -{deadband}i64 && raw < {deadband}i64 {{ 0i64 }} else {{ raw }};`.\n\
   - Filter update: `let acc: i64 = (alpha_q8 * x + beta_q8 * y_prev + 64i64 * (x - x_prev)) >> 8i64;`.\n\
   - Saturate to `[{clamp_lo}i64, {clamp_hi}i64]` -> `y`.\n\
   - Accumulate `energy += if y < 0i64 {{ -y }} else {{ y }};`.\n\
   - Update `x_prev = x; y_prev = y;`.\n\
3. Return `(y_prev << 16i64) + (energy & 0xFFFFi64)`."
    );

    let prompt = format!(
        "Task ID: {task_id}\n\
Function signature:\n```rust\n{}\n```\n\n\
Specification:\n{spec}\n\n\
Public examples:\n{}\n\n\
Emit ONLY the complete Noble Rust-subset function starting with the exact `/// @` contract lines listed in Specification above inside a single ```rust block.",
        NobleNssaT3Family::Q16IirFilter.signature(),
        public_checks.join("\n")
    );

    BuiltT3Task {
        prompt,
        public_checks,
        public_cases,
        hidden_cases: all_cases,
        require_ct: false,
        require_pre_count: 4,
        require_post_count: 0,
        max_nssa_stmts: Some(384),
        max_nssa_branches: None,
    }
}

fn build_wal_ring_commit(rng: &mut Rng64, task_id: &str) -> BuiltT3Task {
    let crc_salt = rng_range(rng, 0x101, 0x7FFF);
    let max_payload = rng_range(rng, 200, 10_000);

    let eval_ref = |init_ring: &[u8], entries: &[u8], n_entries: u64| -> (i64, Vec<u8>) {
        let orig = init_ring.to_vec();
        if n_entries > 8 {
            return (-1, orig);
        }
        let mut head = read_le_u64(init_ring, 0);
        let mut last_seq = read_le_u64(init_ring, 8);
        let mut crc = read_le_u64(init_ring, 16);
        // Pass 1: validate all entries strictly before mutating ring
        let mut expected_seq = last_seq;
        for i in 0..(n_entries as usize) {
            let base = i * 16;
            let seq = read_le_u64(entries, base);
            let val = read_le_u64(entries, base + 8);
            if seq != expected_seq + 1 {
                return (-2, orig);
            }
            if val > max_payload {
                return (-3, orig);
            }
            expected_seq = seq;
        }
        // Pass 2: atomic commit into ring header (bytes 0..24) + 8 x 8-byte slots (bytes 24..88)
        let mut ring = init_ring.to_vec();
        for i in 0..(n_entries as usize) {
            let base = i * 16;
            let seq = read_le_u64(entries, base);
            let val = read_le_u64(entries, base + 8);
            let slot = (head & 7) as usize;
            write_le_u64(&mut ring, 24 + slot * 8, val);
            head = head.wrapping_add(1);
            last_seq = seq;
            crc = (crc ^ val ^ seq ^ crc_salt) & 0x7FFF_FFFF;
        }
        write_le_u64(&mut ring, 0, head);
        write_le_u64(&mut ring, 8, last_seq);
        write_le_u64(&mut ring, 16, crc);
        (crc as i64, ring)
    };

    let mut all_cases = Vec::with_capacity(NOBLE_HIDDEN_CASES_PER_TASK);
    let mut public_cases = Vec::with_capacity(NOBLE_PUBLIC_CASES_PER_TASK);
    let mut public_checks = Vec::with_capacity(NOBLE_PUBLIC_CASES_PER_TASK);
    for idx in 0..NOBLE_HIDDEN_CASES_PER_TASK {
        let mut ring = vec![0u8; 88];
        let h0 = rng_range(rng, 0, 15);
        let s0 = rng_range(rng, 1, 50);
        let c0 = rng_range(rng, 1, 0xFFFF);
        write_le_u64(&mut ring, 0, h0);
        write_le_u64(&mut ring, 8, s0);
        write_le_u64(&mut ring, 16, c0);
        let mut entries = vec![0u8; 128];
        let n_entries = match idx {
            0 => 0,
            1 => 3,
            _ => rng_range(rng, 1, 8),
        };
        for i in 0..(n_entries as usize) {
            let seq = if idx == 2 && i == 0 {
                s0 + 2 // non-monotonic -> -2
            } else {
                s0 + (i as u64) + 1
            };
            let val = if idx == 3 && i + 1 == (n_entries as usize) {
                max_payload + 7 // exceeds max_payload -> -3 (tests atomic rollback!)
            } else {
                rng_range(rng, 0, max_payload)
            };
            write_le_u64(&mut entries, i * 16, seq);
            write_le_u64(&mut entries, i * 16 + 8, val);
        }
        let (ret, exp_ring) = eval_ref(&ring, &entries, n_entries);
        let c = json_case(
            vec![
                json_buf_arg(&ring),
                json_buf_arg(&entries),
                json_u64_arg(n_entries),
            ],
            ret,
            Some(&exp_ring),
        );
        if idx == 1 || idx == 4 {
            public_cases.push(c.clone());
            public_checks.push(format!(
                "  Example {}: noble_t3_wal_ring_commit(head={}, last_seq={}, n_entries={}) == {}",
                public_checks.len() + 1,
                h0,
                s0,
                n_entries,
                ret
            ));
        }
        all_cases.push(c);
    }

    let spec = format!(
        "Implement an ATOMIC 8-slot WAL circular ring buffer commit kernel \
`noble_t3_wal_ring_commit(ring: &mut [u8], entries: &[u8], n_entries: u64) -> i64`.\n\
Required contracts:\n\
  `/// @pre writable_const 0 88`\n\
  `/// @pre readable_const 1 128`\n\
  `/// @pre arg_bounds 2 0 8`\n\
Layout (`read_u64_le` / `write_u64_le`):\n\
- `ring[0..24]`: header `head@0, last_seq@8, crc@16`. `ring[24..88]`: 8 circular `u64` slots at `24 + slot*8`.\n\
- `entries[0..128]`: up to 8 entries of 16 bytes each at `base = i * 16`: `[seq@base, val@(base+8)]`.\n\
Rules (validate ALL entries in Pass 1 BEFORE writing `ring` so ANY error leaves `ring` 100% UNMODIFIED!):\n\
1. Read `let mut head: u64 = read_u64_le(ring, 0u64); let mut last_seq: u64 = read_u64_le(ring, 8u64); let mut crc: u64 = read_u64_le(ring, 16u64);`.\n\
2. Pass 1 (`for i in 0u64..n_entries`, NEVER `while`/`loop`):\n\
   - Read `seq` at `i * 16u64` and `val` at `i * 16u64 + 8u64` from `entries`.\n\
   - Require `seq == expected_seq + 1u64` (else return `-2i64`) and `val <= {max_payload}u64` (else return `-3i64`).\n\
   - Advance `expected_seq = seq`.\n\
3. Pass 2 (`for i in 0u64..n_entries`): for each entry `(seq, val)`:\n\
   - `let slot: u64 = head & 7u64;` -> `write_u64_le(ring, 24u64 + (slot << 3u64), val);`.\n\
   - `head = head.wrapping_add(1u64); last_seq = seq; crc = (crc ^ val ^ seq ^ {crc_salt}u64) & 0x7FFF_FFFFu64;`.\n\
4. Write updated `head@0`, `last_seq@8`, `crc@16` to `ring` and return `crc as i64`."
    );

    let prompt = format!(
        "Task ID: {task_id}\n\
Function signature:\n```rust\n{}\n```\n\n\
Specification:\n{spec}\n\n\
Public examples:\n{}\n\n\
Emit ONLY the complete Noble Rust-subset function starting with the exact `/// @` contract lines listed in Specification above inside a single ```rust block.",
        NobleNssaT3Family::WalRingCommit.signature(),
        public_checks.join("\n")
    );

    BuiltT3Task {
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

fn build_ood_merkle_leaf_fold(rng: &mut Rng64, task_id: &str) -> BuiltT3Task {
    let mul_a = (rng_range(rng, 7, 127) << 1) | 1;
    let mul_b = (rng_range(rng, 11, 251) << 1) | 1;
    let level_c = rng_range(rng, 17, 4093);

    let hash_pair = |left: u64, right: u64, salt: u64| -> u64 {
        let m = left
            .wrapping_mul(mul_a)
            .wrapping_add(right.wrapping_mul(mul_b))
            ^ salt
            ^ level_c;
        (m ^ (m >> 15)) & 0x7FFF_FFFF
    };

    let eval_ref = |leaves: &[u8], salt: u64| -> i64 {
        let mut h = [0u64; 8];
        for (i, slot) in h.iter_mut().enumerate() {
            let mut acc = salt ^ (i as u64);
            for j in 0..8usize {
                acc = acc
                    .wrapping_mul(mul_a)
                    .wrapping_add(u64::from(leaves[i * 8 + j]))
                    & 0x7FFF_FFFF;
            }
            *slot = acc;
        }
        let n0 = hash_pair(h[0], h[1], salt);
        let n1 = hash_pair(h[2], h[3], salt);
        let n2 = hash_pair(h[4], h[5], salt);
        let n3 = hash_pair(h[6], h[7], salt);
        let p0 = hash_pair(n0, n1, salt);
        let p1 = hash_pair(n2, n3, salt);
        hash_pair(p0, p1, salt) as i64
    };

    let mut all_cases = Vec::with_capacity(NOBLE_HIDDEN_CASES_PER_TASK);
    let mut public_cases = Vec::with_capacity(NOBLE_PUBLIC_CASES_PER_TASK);
    let mut public_checks = Vec::with_capacity(NOBLE_PUBLIC_CASES_PER_TASK);
    for idx in 0..NOBLE_HIDDEN_CASES_PER_TASK {
        let leaves = if idx == 0 {
            vec![0u8; 64]
        } else if idx == 1 {
            vec![0xA5u8; 64]
        } else {
            rng_bytes(rng, 64)
        };
        let salt = rng_range(rng, 1, 0xFFFF);
        let ret = eval_ref(&leaves, salt);
        let c = json_case(vec![json_buf_arg(&leaves), json_u64_arg(salt)], ret, None);
        if idx == 2 || idx == 5 {
            public_cases.push(c.clone());
            public_checks.push(format!(
                "  Example {}: noble_t3_ood_merkle_leaf_fold(leaves[0..8]={}, salt={}) == {}",
                public_checks.len() + 1,
                fmt_bytes_preview(&leaves, 8),
                salt,
                ret
            ));
        }
        all_cases.push(c);
    }

    let spec = format!(
        "Implement an OOD 3-level binary Merkle tree fold over 8 x 8-byte leaves \
`noble_t3_ood_merkle_leaf_fold(leaves: &[u8], salt: u64) -> i64`.\n\
Required contracts:\n\
  `/// @pre readable_const 0 64`\n\
Algorithm:\n\
1. For each leaf `i in 0..8`, hash its 8 bytes `leaves[i*8 .. i*8+8]`:\n\
   `let mut acc: u64 = salt ^ i;` then `for j in 0u64..8u64`: `acc = (acc.wrapping_mul({mul_a}u64).wrapping_add(leaves[i*8 + j] as u64)) & 0x7FFF_FFFFu64;` -> `h0..h7`.\n\
2. Define pair mixer `mix(left, right)`:\n\
   `let m: u64 = left.wrapping_mul({mul_a}u64).wrapping_add(right.wrapping_mul({mul_b}u64)) ^ salt ^ {level_c}u64;`\n\
   `let res: u64 = (m ^ (m >> 15u64)) & 0x7FFF_FFFFu64;`.\n\
3. Level 1: `n0 = mix(h0, h1)`, `n1 = mix(h2, h3)`, `n2 = mix(h4, h5)`, `n3 = mix(h6, h7)`.\n\
   Level 2: `p0 = mix(n0, n1)`, `p1 = mix(n2, n3)`.\n\
   Root: `return mix(p0, p1) as i64;`."
    );

    let prompt = format!(
        "Task ID: {task_id}\n\
Function signature:\n```rust\n{}\n```\n\n\
Specification:\n{spec}\n\n\
Public examples:\n{}\n\n\
Emit ONLY the complete Noble Rust-subset function starting with the exact `/// @` contract lines listed in Specification above inside a single ```rust block.",
        NobleNssaT3Family::OodMerkleLeafFold.signature(),
        public_checks.join("\n")
    );

    BuiltT3Task {
        prompt,
        public_checks,
        public_cases,
        hidden_cases: all_cases,
        require_ct: false,
        require_pre_count: 1,
        require_post_count: 0,
        max_nssa_stmts: Some(512),
        max_nssa_branches: None,
    }
}

pub fn generate_noble_nssa_t3_epoch_lockbox(
    lockbox_id: &str,
    epoch: EpochIndex,
    cohorts: CohortCount,
) -> Result<GeneratedNobleNssaT2Lockbox, String> {
    if lockbox_id.trim().is_empty() {
        return Err("lockbox_id must be non-empty".into());
    }
    let ep_num = epoch.get();
    let seed_domain = format!("{NOBLE_NSSA_T3_EPOCH_SEED_DOMAIN}:epoch={ep_num}");
    let families = &NobleNssaT3Family::ALL;
    let cohort_count = cohorts.get();
    let episodes_per_cohort = families.len();
    let total_episodes = cohort_count * episodes_per_cohort;
    let total_hidden_tests = total_episodes * NOBLE_HIDDEN_CASES_PER_TASK;
    let pop_hash = sha256_hex(
        format!("{seed_domain}:{lockbox_id}:cohorts={cohort_count}").as_bytes(),
    );
    let population_id = format!("pop-noble-nssa-t3-ep{ep_num}-{}", &pop_hash[..12]);

    let mut cohort_seeds = Vec::with_capacity(cohort_count);
    let mut public_tasks = Vec::with_capacity(total_episodes);
    let mut sealed_contracts = Vec::with_capacity(total_episodes);

    for cohort_idx in 0..cohort_count {
        let cseed = seed_from_tag(&format!(
            "{seed_domain}:{lockbox_id}:cohort:{cohort_idx}"
        ));
        cohort_seeds.push(cseed);
        for (ep_idx, fam) in families.iter().copied().enumerate() {
            let task_id = format!("noble_t3_ep{ep_num}_c{cohort_idx:02}_e{ep_idx}");
            let ttag = format!(
                "{seed_domain}:{lockbox_id}:{cohort_idx}:{ep_idx}:{}",
                fam.family_id()
            );
            let mut rng = Rng64::from_domain(&ttag);
            let built = match fam {
                NobleNssaT3Family::CtHmacPad => build_ct_hmac_pad(&mut rng, &task_id),
                NobleNssaT3Family::RleFrameDecode => build_rle_frame_decode(&mut rng, &task_id),
                NobleNssaT3Family::Q16IirFilter => build_q16_iir_filter(&mut rng, &task_id),
                NobleNssaT3Family::WalRingCommit => build_wal_ring_commit(&mut rng, &task_id),
                NobleNssaT3Family::OodMerkleLeafFold => build_ood_merkle_leaf_fold(&mut rng, &task_id),
            };

            let mut pub_m = BTreeMap::new();
            pub_m.insert("task_id".into(), JsonValue::String(task_id.clone()));
            pub_m.insert("epoch".into(), JsonValue::Uint(u64::from(ep_num)));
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
    pub_root.insert("epoch".into(), JsonValue::Uint(u64::from(ep_num)));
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
    sealed_root.insert("epoch".into(), JsonValue::Uint(u64::from(ep_num)));
    sealed_root.insert("contracts".into(), JsonValue::Array(sealed_contracts));
    let sealed_contracts_json = JsonValue::Object(sealed_root);

    let public_tasks_sha256 = sha256_hex(to_pretty_string(&public_tasks_json).as_bytes());
    let sealed_contracts_sha256 = sha256_hex(to_pretty_string(&sealed_contracts_json).as_bytes());

    let manifest = NobleNssaT2Manifest {
        schema_version: NOBLE_NSSA_T2_MANIFEST_SCHEMA.into(),
        lockbox_id: lockbox_id.into(),
        population_id: population_id.clone(),
        seed_domain,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::ParseLimits;
    use crate::noble_nssa_t2_lockbox::{
        grade_noble_nssa_t2_outcomes, is_ood_noble_nssa_family,
        parse_noble_nssa_t2_sealed_contracts_bytes, verify_noble_nssa_t2_public_zero_leak,
    };
    use crate::python_algo_lockbox::{
        PyAlgoErrorCode, PyAlgoResponse, PyAlgoSubmission, PyAlgoSubmissionArm,
        SinglePyEvalOutcome,
    };
    use crate::python_algo_tiered::GradeAttempt;

    #[test]
    fn t3_epochs_are_cryptographically_disjoint_and_zero_leak() {
        let c = CohortCount::new(4).expect("4 cohorts valid");
        let ep0 = generate_noble_nssa_t3_epoch_lockbox("t3-ep0", EpochIndex::new(0).unwrap(), c)
            .expect("ep0");
        let ep1 = generate_noble_nssa_t3_epoch_lockbox("t3-ep1", EpochIndex::new(1).unwrap(), c)
            .expect("ep1");
        assert_eq!(ep0.manifest.total_episodes, 20);
        assert_eq!(ep0.manifest.episodes_per_cohort, 5);
        assert_ne!(ep0.manifest.population_id, ep1.manifest.population_id);
        assert_ne!(
            ep0.manifest.public_tasks_sha256,
            ep1.manifest.public_tasks_sha256
        );
        assert_ne!(ep0.manifest.cohort_seeds, ep1.manifest.cohort_seeds);
        let pub_bytes = to_pretty_string(&ep0.public_tasks_json).into_bytes();
        verify_noble_nssa_t2_public_zero_leak(
            &pub_bytes,
            Some(&ep0.manifest),
            ParseLimits::default(),
        )
        .expect("zero leak");
    }

    #[test]
    fn t3_grades_split_in_family_and_ood_and_refuses_replay() {
        let c = CohortCount::new(4).expect("4 cohorts valid");
        let gen = generate_noble_nssa_t3_epoch_lockbox("t3-grade", EpochIndex::new(3).unwrap(), c)
            .expect("gen");
        let contracts = parse_noble_nssa_t2_sealed_contracts_bytes(
            to_pretty_string(&gen.sealed_contracts_json).as_bytes(),
            ParseLimits::default(),
        )
        .expect("contracts");
        assert_eq!(contracts.len(), 20);
        assert_eq!(
            contracts
                .iter()
                .filter(|x| is_ood_noble_nssa_family(&x.family))
                .count(),
            4
        );

        let mk_arm = |name: &str| PyAlgoSubmissionArm {
            arm_id: name.into(),
            model_sha256: "a".repeat(64),
            responses: contracts
                .iter()
                .map(|ct| PyAlgoResponse {
                    task_id: ct.task_id.clone(),
                    code: String::new(),
                    claimed_pass: false,
                })
                .collect(),
        };
        let sub = PyAlgoSubmission {
            lockbox_id: "t3-grade".into(),
            arms: vec![mk_arm("G2"), mk_arm("G3")],
        };
        let mut outcomes = BTreeMap::new();
        outcomes.insert(
            "G2".into(),
            contracts
                .iter()
                .map(|ct| {
                    let pass = is_ood_noble_nssa_family(&ct.family);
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
                .collect(),
        );
        outcomes.insert(
            "G3".into(),
            contracts
                .iter()
                .map(|_| SinglePyEvalOutcome {
                    passed: true,
                    public_passed: true,
                    hidden_passed_count: 20,
                    err_code: PyAlgoErrorCode::ENone,
                })
                .collect(),
        );

        let graded = grade_noble_nssa_t2_outcomes(
            &gen.manifest,
            &contracts,
            &sub,
            &outcomes,
            &gen.initial_ledger,
            GradeAttempt {
                submission_sha256: &"b".repeat(64),
                consumed_at: "2026-12-23T20:00:00Z",
            },
        )
        .expect("grade ok");
        let v_obj = graded
            .aggregate_verdict_json
            .as_object()
            .expect("verdict obj");
        assert_eq!(
            v_obj.get("in_family_episode_count").and_then(JsonValue::as_u64),
            Some(16)
        );
        assert_eq!(
            v_obj.get("ood_episode_count").and_then(JsonValue::as_u64),
            Some(4)
        );
        // 2nd replay MUST be refused!
        let second = grade_noble_nssa_t2_outcomes(
            &gen.manifest,
            &contracts,
            &sub,
            &outcomes,
            &graded.updated_ledger,
            GradeAttempt {
                submission_sha256: &"b".repeat(64),
                consumed_at: "2026-12-23T20:01:00Z",
            },
        );
        let err = match second {
            Ok(_) => panic!("2nd replay must be refused"),
            Err(e) => e,
        };
        assert!(err.contains("E_LOCKBOX_REPLAY_REFUSED"));
    }
}

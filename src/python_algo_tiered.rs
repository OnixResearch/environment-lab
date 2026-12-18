#![forbid(unsafe_code)]

//! Shared pure functional core for the tiered Path-A `K = 4` python-algo blind lockboxes
//! (`python_algo_t2_lockbox`, `python_algo_t3_lockbox`, ...).
//!
//! Each tier supplies only its four algorithm families (parameter sampling, self-contained
//! prompt text, Rust reference oracle and test-case generation) through [`TieredFamily`] plus a
//! static [`TieredSchemas`] descriptor. Everything else is shared here so the tiers cannot drift:
//!
//! - **Typed cohort count ([`CohortCount`], `4..=32`, default `8`):** cohort count is a domain
//!   newtype validated at construction, so manifests, generation and grading never hardcode
//!   `32` tasks / `512` hidden tests.
//! - **Deterministic SHA-256 domain-separated SplitMix64 generation** (`seed_domain | lockbox_id |
//!   task_id | family_id`), byte-identical to the original Tier-2 generator for `8` cohorts.
//! - **Strictly stripped public export** (`expected == {}`, `hidden_tests == []`).
//! - **Multi-arm single-use grading** (`2..=16` arms) with complete ordered
//!   `all_paired_comparisons` covered by `verdict_digest_sha256`, and `E_LOCKBOX_REPLAY_REFUSED`
//!   on any 2nd replay.

use crate::json::{parse_bounded_bytes, to_pretty_string, JsonValue, ParseLimits};
use crate::python_algo_lockbox::{
    GradedPyAlgoBundle, PyAlgoErrorCode, PyAlgoSubmission, PyAlgoTestCase, SealedPyAlgoContract,
    SinglePyEvalOutcome, MAX_ARMS,
};
use crate::rsi::{LockboxConsumptionReceipt, LockboxLedger};
use crate::sha256::sha256_hex;
use crate::stats::{evaluate_paired_cohorts, CohortPairedSummary, PairedCounts, PairedTestResult};
use std::collections::{BTreeMap, BTreeSet};

pub const EPISODES_PER_COHORT: usize = 4;
pub const PUBLIC_CHECKS_PER_TASK: usize = 2;
pub const HIDDEN_TESTS_PER_TASK: usize = 16;

pub const MIN_COHORTS: usize = 4;
pub const MAX_COHORTS: usize = 32;
pub const DEFAULT_COHORTS: usize = 8;

const _: () = assert!(MIN_COHORTS <= DEFAULT_COHORTS && DEFAULT_COHORTS <= MAX_COHORTS);
// Every family must appear equally often in every lockbox.
const _: () = assert!(EPISODES_PER_COHORT == 4);

/// Validated number of cohorts in a tiered python-algo lockbox (`4..=32`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CohortCount(usize);

impl CohortCount {
    /// The backward-compatible default (`8` cohorts = `32` tasks = `512` hidden tests/arm).
    pub const DEFAULT: Self = Self(DEFAULT_COHORTS);

    /// Validates `n` against `MIN_COHORTS..=MAX_COHORTS`.
    pub fn new(n: usize) -> Result<Self, String> {
        if (MIN_COHORTS..=MAX_COHORTS).contains(&n) {
            Ok(Self(n))
        } else {
            Err(format!(
                "cohort count {n} out of range (expected {MIN_COHORTS}..={MAX_COHORTS})"
            ))
        }
    }

    /// Parses a CLI `--cohorts` value.
    pub fn parse(raw: &str) -> Result<Self, String> {
        let n: usize = raw
            .trim()
            .parse()
            .map_err(|_| format!("invalid --cohorts value `{raw}` (expected integer)"))?;
        Self::new(n)
    }

    #[must_use]
    pub const fn get(self) -> usize {
        self.0
    }

    #[must_use]
    pub const fn total_episodes(self) -> usize {
        self.0 * EPISODES_PER_COHORT
    }

    #[must_use]
    pub const fn total_hidden_tests(self) -> usize {
        self.total_episodes() * HIDDEN_TESTS_PER_TASK
    }
}

/// Static per-tier identity: schema versions, seed domain, task-id prefix and display labels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TieredSchemas {
    /// Lower-case CLI label, e.g. `python-algo-t2`.
    pub tier_label: &'static str,
    /// Markdown title label, e.g. `Python-Algo-T2`.
    pub title_label: &'static str,
    pub seed_domain: &'static str,
    pub task_id_prefix: &'static str,
    pub manifest: &'static str,
    pub public: &'static str,
    pub sealed: &'static str,
    pub export_receipt: &'static str,
    pub verdict: &'static str,
    pub receipt: &'static str,
}

// ---------------------------------------------------------------------------
// Deterministic SplitMix64 PRNG (SHA-256 domain-separated)
// ---------------------------------------------------------------------------

pub(crate) struct Rng64(u64);

impl Rng64 {
    pub(crate) fn from_domain(tag: &str) -> Self {
        let hex = sha256_hex(tag.as_bytes());
        let seed = u64::from_str_radix(&hex[..16], 16).unwrap_or(0x7254_C0DE_51A7_9E37);
        Self(seed)
    }

    pub(crate) fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub(crate) fn range_u64(&mut self, lo: u64, hi_inclusive: u64) -> u64 {
        if hi_inclusive <= lo {
            return lo;
        }
        let span = hi_inclusive - lo + 1;
        lo + (self.next_u64() % span)
    }

    pub(crate) fn range_i64(&mut self, lo: i64, hi_inclusive: i64) -> i64 {
        if hi_inclusive <= lo {
            return lo;
        }
        let span = (hi_inclusive as i128 - lo as i128 + 1) as u64;
        lo + (self.next_u64() % span) as i64
    }
}

/// One generated blind task instance: self-contained prompt + public checks + sealed hidden tests.
pub(crate) struct TieredTaskInstance {
    pub prompt: String,
    pub public_checks: Vec<PyAlgoTestCase>,
    pub hidden_tests: Vec<PyAlgoTestCase>,
}

/// A tier's four router-aligned algorithm families.
pub(crate) trait TieredFamily: Copy + 'static {
    const ALL: [Self; EPISODES_PER_COHORT];
    fn family_id(self) -> &'static str;
    fn fn_name(self) -> &'static str;
    fn signature(self) -> &'static str;
    fn generate(self, rng: &mut Rng64) -> TieredTaskInstance;
}

// ---------------------------------------------------------------------------
// Manifest
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct TieredPyAlgoManifest {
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

impl TieredPyAlgoManifest {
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

    /// Parses and validates a manifest for the given tier. All shape fields (`cohort_count`,
    /// `total_episodes`, `total_hidden_tests`, `cohort_seeds`) are read from the manifest and
    /// cross-checked for internal consistency rather than assumed.
    pub fn from_bytes(
        bytes: &[u8],
        limits: ParseLimits,
        schemas: &TieredSchemas,
    ) -> Result<Self, String> {
        let v = parse_bounded_bytes(bytes, limits).map_err(|e| e.to_string())?;
        let obj = v.as_object().ok_or("manifest must be JSON object")?;
        let schema_version = req_str(obj, "schema_version")?;
        if schema_version != schemas.manifest {
            return Err(format!(
                "unsupported {} manifest schema `{schema_version}`",
                schemas.tier_label
            ));
        }
        let seeds_arr = obj
            .get("cohort_seeds")
            .and_then(JsonValue::as_array)
            .ok_or("manifest missing `cohort_seeds`")?;
        let mut cohort_seeds = Vec::with_capacity(seeds_arr.len().min(MAX_COHORTS));
        for s in seeds_arr {
            match s {
                JsonValue::Uint(u) => cohort_seeds.push(*u),
                JsonValue::Int(i) if *i >= 0 => cohort_seeds.push(*i as u64),
                _ => return Err("cohort_seeds must contain non-negative integers".into()),
            }
        }
        let manifest = Self {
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
        };
        manifest.validate_shape(schemas)?;
        Ok(manifest)
    }

    /// Returns the validated cohort count.
    pub fn cohorts(&self) -> Result<CohortCount, String> {
        CohortCount::new(self.cohort_count)
    }

    fn validate_shape(&self, schemas: &TieredSchemas) -> Result<(), String> {
        if self.seed_domain != schemas.seed_domain {
            return Err(format!(
                "manifest seed_domain `{}` != expected `{}`",
                self.seed_domain, schemas.seed_domain
            ));
        }
        let cohorts = self.cohorts()?;
        if self.episodes_per_cohort != EPISODES_PER_COHORT {
            return Err(format!(
                "manifest episodes_per_cohort {} != {EPISODES_PER_COHORT}",
                self.episodes_per_cohort
            ));
        }
        if self.total_episodes != cohorts.total_episodes() {
            return Err(format!(
                "manifest total_episodes {} != cohort_count {} x {EPISODES_PER_COHORT}",
                self.total_episodes, self.cohort_count
            ));
        }
        if self.hidden_tests_per_task != HIDDEN_TESTS_PER_TASK {
            return Err(format!(
                "manifest hidden_tests_per_task {} != {HIDDEN_TESTS_PER_TASK}",
                self.hidden_tests_per_task
            ));
        }
        if self.total_hidden_tests != cohorts.total_hidden_tests() {
            return Err(format!(
                "manifest total_hidden_tests {} != total_episodes {} x {HIDDEN_TESTS_PER_TASK}",
                self.total_hidden_tests, self.total_episodes
            ));
        }
        if self.cohort_seeds.len() != self.cohort_count {
            return Err(format!(
                "manifest cohort_seeds len {} != cohort_count {}",
                self.cohort_seeds.len(),
                self.cohort_count
            ));
        }
        Ok(())
    }
}

pub struct GeneratedTieredPyAlgoLockbox {
    pub manifest: TieredPyAlgoManifest,
    pub public_tasks_json: JsonValue,
    pub sealed_contracts_json: JsonValue,
    pub initial_ledger: LockboxLedger,
}

/// Deterministically generates a sealed tiered lockbox with `cohorts x 4` tasks.
pub(crate) fn generate_tiered_lockbox<F: TieredFamily>(
    schemas: &TieredSchemas,
    lockbox_id: &str,
    cohorts: CohortCount,
) -> Result<GeneratedTieredPyAlgoLockbox, String> {
    if lockbox_id.trim().is_empty() {
        return Err("lockbox_id must not be empty".into());
    }
    let seed_domain = schemas.seed_domain;
    let cohort_count = cohorts.get();
    let total_episodes = cohorts.total_episodes();
    let mut public_tasks = Vec::with_capacity(total_episodes);
    let mut sealed_contracts = Vec::with_capacity(total_episodes);
    let mut cohort_seeds = Vec::with_capacity(cohort_count);

    for cohort in 0..cohort_count {
        let mut c_rng = Rng64::from_domain(&format!("{seed_domain}|{lockbox_id}|cohort-{cohort}"));
        cohort_seeds.push(c_rng.next_u64());

        for ep in 0..EPISODES_PER_COHORT {
            let family = F::ALL[(cohort + ep) % F::ALL.len()];
            let task_id = format!("{}-c{cohort}-e{ep:02}", schemas.task_id_prefix);
            let mut t_rng = Rng64::from_domain(&format!(
                "{seed_domain}|{lockbox_id}|{task_id}|{}",
                family.family_id()
            ));
            let TieredTaskInstance {
                prompt,
                public_checks,
                hidden_tests,
            } = family.generate(&mut t_rng);

            let mut pub_obj = BTreeMap::new();
            pub_obj.insert("task_id".into(), JsonValue::String(task_id.clone()));
            pub_obj.insert("cohort_index".into(), JsonValue::Uint(cohort as u64));
            pub_obj.insert("episode_index".into(), JsonValue::Uint(ep as u64));
            pub_obj.insert("fn_name".into(), JsonValue::String(family.fn_name().into()));
            pub_obj.insert(
                "signature".into(),
                JsonValue::String(family.signature().into()),
            );
            pub_obj.insert("prompt".into(), JsonValue::String(prompt));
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
                family: family.family_id().into(),
                fn_name: family.fn_name().into(),
                signature: family.signature().into(),
                public_checks,
                hidden_tests,
            });
        }
    }

    let population_id = format!("pop-{lockbox_id}-v1");

    let mut pub_root = BTreeMap::new();
    pub_root.insert(
        "schema_version".into(),
        JsonValue::String(schemas.public.into()),
    );
    pub_root.insert("lockbox_id".into(), JsonValue::String(lockbox_id.into()));
    pub_root.insert(
        "population_id".into(),
        JsonValue::String(population_id.clone()),
    );
    pub_root.insert("cohort_count".into(), JsonValue::Uint(cohort_count as u64));
    pub_root.insert(
        "episodes_per_cohort".into(),
        JsonValue::Uint(EPISODES_PER_COHORT as u64),
    );
    pub_root.insert(
        "total_episodes".into(),
        JsonValue::Uint(total_episodes as u64),
    );
    pub_root.insert("tasks".into(), JsonValue::Array(public_tasks));
    let public_tasks_json = JsonValue::Object(pub_root);

    let mut sealed_root = BTreeMap::new();
    sealed_root.insert(
        "schema_version".into(),
        JsonValue::String(schemas.sealed.into()),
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

    let manifest = TieredPyAlgoManifest {
        schema_version: schemas.manifest.into(),
        lockbox_id: lockbox_id.into(),
        population_id: population_id.clone(),
        seed_domain: seed_domain.into(),
        cohort_count,
        episodes_per_cohort: EPISODES_PER_COHORT,
        total_episodes,
        hidden_tests_per_task: HIDDEN_TESTS_PER_TASK,
        total_hidden_tests: cohorts.total_hidden_tests(),
        cohort_seeds,
        public_tasks_sha256,
        sealed_contracts_sha256,
    };

    let mut entries = BTreeMap::new();
    entries.insert(
        lockbox_id.into(),
        LockboxConsumptionReceipt {
            lockbox_id: lockbox_id.into(),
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

    Ok(GeneratedTieredPyAlgoLockbox {
        manifest,
        public_tasks_json,
        sealed_contracts_json,
        initial_ledger,
    })
}

/// Verifies the zero-leak invariants of a public export (`expected == {}`, `hidden_tests == []`,
/// exactly 2 public checks, no forbidden keys). When a manifest is supplied, the task count and
/// root `cohort_count` / `total_episodes` are checked against the manifest (never hardcoded).
pub fn verify_tiered_public_zero_leak(
    public_bytes: &[u8],
    manifest: Option<&TieredPyAlgoManifest>,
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
        for (key, want) in [
            ("cohort_count", m.cohort_count),
            ("total_episodes", m.total_episodes),
        ] {
            match obj.get(key) {
                Some(JsonValue::Uint(u)) if *u == want as u64 => {}
                Some(JsonValue::Int(i)) if *i >= 0 && *i as u64 == want as u64 => {}
                _ => {
                    return Err(format!(
                        "public_tasks.json `{key}` does not match manifest value {want}"
                    ));
                }
            }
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
        match tobj.get("public_checks") {
            Some(JsonValue::Array(a)) if a.len() == PUBLIC_CHECKS_PER_TASK => {}
            _ => {
                return Err(format!(
                    "tasks[{idx}].public_checks must contain exactly {PUBLIC_CHECKS_PER_TASK} checks"
                ));
            }
        }
        for forbidden in [
            "family",
            "hidden_expected_outputs",
            "reference_code",
            "reference_source",
            "solution",
            "hidden_outputs",
            "sealed_answers",
        ] {
            if tobj.contains_key(forbidden) {
                return Err(format!(
                    "E_LOCKBOX_ZERO_LEAK_VIOLATION: tasks[{idx}] contains forbidden key `{forbidden}`"
                ));
            }
        }
    }
    Ok(())
}

pub fn build_tiered_export_receipt(
    schemas: &TieredSchemas,
    manifest: &TieredPyAlgoManifest,
) -> JsonValue {
    let mut m = BTreeMap::new();
    m.insert(
        "schema_version".into(),
        JsonValue::String(schemas.export_receipt.into()),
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

pub fn parse_tiered_sealed_contracts_bytes(
    bytes: &[u8],
    limits: ParseLimits,
    schemas: &TieredSchemas,
) -> Result<Vec<SealedPyAlgoContract>, String> {
    let val = parse_bounded_bytes(bytes, limits).map_err(|e| e.to_string())?;
    let obj = val
        .as_object()
        .ok_or("sealed_contracts.json must be object")?;
    let schema = req_str(obj, "schema_version")?;
    if schema != schemas.sealed {
        return Err(format!(
            "unsupported {} sealed contracts schema `{schema}`",
            schemas.tier_label
        ));
    }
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
// Pure Aggregate Grading Core
// ---------------------------------------------------------------------------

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
            JsonValue::Uint(total_episodes as u64),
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
            JsonValue::Float(self.passed_episodes as f64 / total_episodes as f64),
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
            JsonValue::Uint(total_hidden_tests as u64),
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
    manifest: &TieredPyAlgoManifest,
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

fn validate_contracts_against_manifest(
    manifest: &TieredPyAlgoManifest,
    contracts: &[SealedPyAlgoContract],
) -> Result<(), String> {
    if contracts.len() != manifest.total_episodes {
        return Err(format!(
            "contract count {} mismatches manifest total_episodes {}",
            contracts.len(),
            manifest.total_episodes
        ));
    }
    if manifest.cohort_seeds.len() != manifest.cohort_count {
        return Err(format!(
            "manifest cohort_seeds len {} != cohort_count {}",
            manifest.cohort_seeds.len(),
            manifest.cohort_count
        ));
    }
    let mut seen_ids: BTreeSet<&str> = BTreeSet::new();
    for c in contracts {
        if c.cohort_index >= manifest.cohort_count {
            return Err(format!(
                "contract `{}` cohort_index {} out of range for manifest cohort_count {}",
                c.task_id, c.cohort_index, manifest.cohort_count
            ));
        }
        if c.hidden_tests.len() != manifest.hidden_tests_per_task {
            return Err(format!(
                "contract `{}` has {} hidden tests (manifest hidden_tests_per_task {})",
                c.task_id,
                c.hidden_tests.len(),
                manifest.hidden_tests_per_task
            ));
        }
        if !seen_ids.insert(c.task_id.as_str()) {
            return Err(format!("duplicate sealed contract task_id `{}`", c.task_id));
        }
    }
    Ok(())
}

/// Identity of one grading attempt: the submitted bundle's digest and the shell-supplied
/// consumption timestamp (wall-clock stays at the imperative shell).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GradeAttempt<'a> {
    pub submission_sha256: &'a str,
    pub consumed_at: &'a str,
}

/// Pure single-use grading core: enforces single-use ledger consumption (`E_LOCKBOX_REPLAY_REFUSED`
/// on 2nd replay) and aggregates pre-executed outcomes into a zero-leak verdict bundle.
pub fn grade_tiered_outcomes(
    schemas: &TieredSchemas,
    manifest: &TieredPyAlgoManifest,
    contracts: &[SealedPyAlgoContract],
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
    validate_contracts_against_manifest(manifest, contracts)?;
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

    let mut verdict_map = BTreeMap::new();
    verdict_map.insert(
        "schema_version".into(),
        JsonValue::String(schemas.verdict.into()),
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
        JsonValue::String(schemas.receipt.into()),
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
    fn cohort_count_bounds_and_derived_totals() {
        assert!(CohortCount::new(3).is_err());
        assert!(CohortCount::new(33).is_err());
        assert!(CohortCount::parse("x").is_err());
        assert!(CohortCount::parse("-4").is_err());
        let c4 = CohortCount::new(4).expect("4 ok");
        let c32 = CohortCount::parse("32").expect("32 ok");
        assert_eq!(c4.total_episodes(), 16);
        assert_eq!(c32.total_episodes(), 128);
        assert_eq!(CohortCount::DEFAULT.get(), 8);
        assert_eq!(CohortCount::DEFAULT.total_episodes(), 32);
        assert_eq!(CohortCount::DEFAULT.total_hidden_tests(), 512);
        let c16 = CohortCount::parse("16").expect("16 ok");
        assert_eq!(c16.total_episodes(), 64);
        assert_eq!(c16.total_hidden_tests(), 1024);
    }
}

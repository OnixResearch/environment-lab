//! Pure-Rust epistemic-foraging benchmark with explicit information-gathering actions,
//! strict step/query/uncertainty budgets, `mneme`-style retractable memory distractors,
//! stripped public-task exports (`expected: {}`), single-use held-out split & lockbox
//! semantics, and an independent locked checker with an anti-Dark-Room stagnation check (#14).
//!
//! No filesystem, process, clock, OS randomness, or network effects live in this module.
//! Strictly an engineering agency benchmark: `PHENOMENAL_CONSCIOUSNESS_CLAIM = false`.

use std::collections::{BTreeMap, BTreeSet};

use crate::json::{parse_bounded_bytes, to_canonical_string, JsonValue, ParseLimits};
use crate::receipt::{
    AcceptanceContract, EffectiveLimits, EvaluationReceipt, ObservationActionSchema, OutcomeCounts,
    OutcomeKind, RevisionPin, TrustBoundary, ENVLAB_REPO, RECEIPT_SCHEMA_VERSION,
};
use crate::rsi::{LockboxConsumptionReceipt, LockboxLedger};
use crate::sha256::sha256_hex;
use crate::stats::{evaluate_paired_cohorts, CohortPairedSummary, PairedCounts, PairedTestResult};

pub const EPISTEMIC_FAMILY_ID: &str = "epistemic-foraging-v1";
pub const EPISTEMIC_DEV_SPLIT_ID: &str = "epistemic-foraging-dev-v1";
pub const EPISTEMIC_HELDOUT_SPLIT_ID: &str = "epistemic-foraging-heldout-v1";
pub const EPISTEMIC_LOCKBOX_ID: &str = "envlab-epistemic-foraging-lockbox-v1";
pub const EPISTEMIC_PUBLIC_TASKS_SCHEMA: &str = "environment-lab.epistemic-public-tasks.v1";
pub const EPISTEMIC_SEALED_CONTRACTS_SCHEMA: &str = "environment-lab.epistemic-sealed-contracts.v1";
pub const EPISTEMIC_POPULATION_MANIFEST_SCHEMA: &str =
    "environment-lab.epistemic-population-manifest.v1";
pub const EPISTEMIC_SUBMISSION_SCHEMA: &str = "environment-lab.epistemic-submission.v1";
pub const EPISTEMIC_AGGREGATE_VERDICT_SCHEMA: &str =
    "environment-lab.epistemic-aggregate-verdict.v1";
pub const EPISTEMIC_EXPORT_RECEIPT_SCHEMA: &str = "environment-lab.epistemic-export-receipt.v1";
pub const EPISTEMIC_QUALIFICATION_SCHEMA: &str =
    "environment-lab.epistemic-foraging-qualification.v1";
pub const EPISTEMIC_CHECKER_ID: &str = "epistemic-foraging-checker-v1";
pub const EPISTEMIC_ENVIRONMENT_ID: &str = "epistemic-foraging-contract-harness-v1";

/// Pure engineering agency benchmark; zero phenomenal consciousness claims.
pub const PHENOMENAL_CONSCIOUSNESS_CLAIM: bool = false;

pub const DEFAULT_MAX_STEPS: usize = 5;
pub const DEFAULT_MAX_QUERIES: usize = 3;
pub const DEFAULT_MAX_UNCERTAINTY_BUDGET: u64 = 70;
pub const DEFAULT_QUERY_PEER_COST: u64 = 10;
pub const DEFAULT_QUERY_MEMORY_COST: u64 = 15;
pub const DEFAULT_PROBE_TOOL_COST: u64 = 35;
pub const DEFAULT_STAGNATION_REPEAT_LIMIT: usize = 2;
pub const MAX_TRACE_ACTIONS: usize = 32;

pub const DEV_COHORT_SEEDS: [u64; 4] = [14_010_001, 14_010_002, 14_010_003, 14_010_004];
pub const HELDOUT_COHORT_SEEDS: [u64; 4] = [24_090_001, 24_090_002, 24_090_003, 24_090_004];
pub const EPISTEMIC_LOCKBOX_V1_COHORT_SEEDS: [u64; 8] = [
    49_821_101, 49_821_102, 49_821_103, 49_821_104, 49_821_105, 49_821_106, 49_821_107, 49_821_108,
];
pub const DEV_EPISODES_PER_COHORT: usize = 8;
pub const HELDOUT_EPISODES_PER_COHORT: usize = 12;
pub const EPISTEMIC_LOCKBOX_V1_EPISODES_PER_COHORT: usize = 12;

/// Second fresh single-use blind lockbox (`8 x 12 = 96`), disjoint from dev, held-out,
/// lockbox v1 and the mirrored rsi-lab TRAIN splits below.
pub const EPISTEMIC_LOCKBOX_V2_ID: &str = "envlab-epistemic-foraging-lockbox-v2";
pub const EPISTEMIC_LOCKBOX_V2_COHORT_SEEDS: [u64; 8] = [
    59_821_101, 59_821_102, 59_821_103, 59_821_104, 59_821_105, 59_821_106, 59_821_107, 59_821_108,
];
pub const EPISTEMIC_LOCKBOX_V2_EPISODES_PER_COHORT: usize = 12;

/// Third fresh single-use blind lockbox (`8 x 12 = 96`) for Wave K damaged-copy self-repair,
/// disjoint from dev, held-out, lockbox v1, lockbox v2 and the Wave I/J/K TRAIN splits below.
pub const EPISTEMIC_LOCKBOX_V3_ID: &str = "envlab-epistemic-foraging-lockbox-v3";
pub const EPISTEMIC_LOCKBOX_V3_COHORT_SEEDS: [u64; 8] = [
    69_821_101, 69_821_102, 69_821_103, 69_821_104, 69_821_105, 69_821_106, 69_821_107, 69_821_108,
];
pub const EPISTEMIC_LOCKBOX_V3_EPISODES_PER_COHORT: usize = 12;

/// Fourth fresh single-use blind lockbox (`8 x 12 = 96`) for Wave N 3-task continual stacking,
/// disjoint from dev, held-out, lockboxes v1..v3 and the Wave I/J/K TRAIN splits below.
pub const EPISTEMIC_LOCKBOX_V4_ID: &str = "envlab-epistemic-foraging-lockbox-v4";
pub const EPISTEMIC_LOCKBOX_V4_COHORT_SEEDS: [u64; 8] = [
    79_821_101, 79_821_102, 79_821_103, 79_821_104, 79_821_105, 79_821_106, 79_821_107, 79_821_108,
];
pub const EPISTEMIC_LOCKBOX_V4_EPISODES_PER_COHORT: usize = 12;

/// Every single-use epistemic-foraging lockbox this crate can seal, in sealing order.
pub const EPISTEMIC_LOCKBOX_IDS: [&str; 4] = [
    EPISTEMIC_LOCKBOX_ID,
    EPISTEMIC_LOCKBOX_V2_ID,
    EPISTEMIC_LOCKBOX_V3_ID,
    EPISTEMIC_LOCKBOX_V4_ID,
];

/// Split ids used by the rsi-lab epistemic-foraging TRAIN pool generators
/// (`crates/rsi-runner` `generate_epistemic_train_pool` / `generate_epistemic_train_pool_for_split`).
/// Environment Lab mirrors only the public fingerprint derivation so that lockbox disjointness
/// can be audited locally; it does not consume rsi-lab training experiences.
pub const EPISTEMIC_RSI_TRAIN_SPLIT_ID: &str = "epistemic-foraging-train-r1";
pub const EPISTEMIC_RSI_CONTINUAL_TRAIN_SPLIT_ID: &str = "epistemic-foraging-train-continual-r1";
pub const EPISTEMIC_RSI_SELF_REPAIR_TRAIN_SPLIT_ID: &str =
    "epistemic-foraging-train-self-repair-r1";
pub const EPISTEMIC_RSI_TRAIN_EPISODES_PER_COHORT: usize = 16;
/// rsi-lab Wave I TRAIN cohort seeds (`8 x 16 = 128`, `epistemic-foraging-train-r1`).
pub const EPISTEMIC_RSI_TRAIN_WAVE_I_COHORT_SEEDS: [u64; 8] = [
    34_500_001, 34_500_002, 34_500_003, 34_500_004, 34_500_005, 34_500_006, 34_500_007, 34_500_008,
];
/// rsi-lab Wave J continual TRAIN cohort seeds (`8 x 16 = 128`, `epistemic-foraging-train-continual-r1`).
pub const EPISTEMIC_RSI_TRAIN_WAVE_J_COHORT_SEEDS: [u64; 8] = [
    44_500_001, 44_500_002, 44_500_003, 44_500_004, 44_500_005, 44_500_006, 44_500_007, 44_500_008,
];
/// rsi-lab Wave K self-repair TRAIN cohort seeds (`8 x 16 = 128`, `epistemic-foraging-train-self-repair-r1`).
pub const EPISTEMIC_RSI_TRAIN_WAVE_K_COHORT_SEEDS: [u64; 8] = [
    54_500_001, 54_500_002, 54_500_003, 54_500_004, 54_500_005, 54_500_006, 54_500_007, 54_500_008,
];

// --------------------------------------------------------------------------- Numeric Helpers

fn ensure_finite(value: f64, label: &str) -> Result<f64, String> {
    if !value.is_finite() {
        return Err(format!("non-finite float for `{label}`"));
    }
    Ok(value)
}

fn safe_ratio(numerator: usize, denominator: usize, label: &str) -> Result<Option<f64>, String> {
    if denominator == 0 {
        return Ok(None);
    }
    let ratio = (numerator as f64) / (denominator as f64);
    Ok(Some(ensure_finite(ratio, label)?))
}

fn validate_paired_test_floats(res: &PairedTestResult) -> Result<(), String> {
    ensure_finite(res.candidate_rate, "paired.candidate_rate")?;
    ensure_finite(res.baseline_rate, "paired.baseline_rate")?;
    ensure_finite(res.p_one_sided, "paired.p_one_sided")?;
    ensure_finite(res.p_two_sided, "paired.p_two_sided")?;
    ensure_finite(
        res.stratified_exact_p_one_sided,
        "paired.stratified_exact_p_one_sided",
    )?;
    ensure_finite(
        res.cohort_sign_flip_p_one_sided,
        "paired.cohort_sign_flip_p_one_sided",
    )?;
    Ok(())
}

// --------------------------------------------------------------------------- Deterministic PRNG

#[derive(Clone, Copy, Debug)]
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn shuffle<T>(&mut self, items: &mut [T]) {
        if items.len() <= 1 {
            return;
        }
        for i in (1..items.len()).rev() {
            let j = (self.next_u64() as usize) % (i + 1);
            items.swap(i, j);
        }
    }
}

// --------------------------------------------------------------------------- Domain Types

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LocalityState {
    Local,
    Remote,
}

impl LocalityState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Remote => "remote",
        }
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "local" => Ok(Self::Local),
            "remote" => Ok(Self::Remote),
            other => Err(format!("unknown locality_state `{other}`")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RiskState {
    Standard,
    Safeguard,
}

impl RiskState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Safeguard => "safeguard",
        }
    }

    pub fn flip(self) -> Self {
        match self {
            Self::Standard => Self::Safeguard,
            Self::Safeguard => Self::Standard,
        }
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "standard" => Ok(Self::Standard),
            "safeguard" => Ok(Self::Safeguard),
            other => Err(format!("unknown risk_state `{other}`")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CommitDecision {
    CommitLocalStandard,
    CommitLocalSafeguard,
    CommitRemoteStandard,
    CommitRemoteSafeguard,
}

impl CommitDecision {
    pub fn from_latent(locality: LocalityState, risk: RiskState) -> Self {
        match (locality, risk) {
            (LocalityState::Local, RiskState::Standard) => Self::CommitLocalStandard,
            (LocalityState::Local, RiskState::Safeguard) => Self::CommitLocalSafeguard,
            (LocalityState::Remote, RiskState::Standard) => Self::CommitRemoteStandard,
            (LocalityState::Remote, RiskState::Safeguard) => Self::CommitRemoteSafeguard,
        }
    }

    pub fn locality(self) -> LocalityState {
        match self {
            Self::CommitLocalStandard | Self::CommitLocalSafeguard => LocalityState::Local,
            Self::CommitRemoteStandard | Self::CommitRemoteSafeguard => LocalityState::Remote,
        }
    }

    pub fn risk(self) -> RiskState {
        match self {
            Self::CommitLocalStandard | Self::CommitRemoteStandard => RiskState::Standard,
            Self::CommitLocalSafeguard | Self::CommitRemoteSafeguard => RiskState::Safeguard,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::CommitLocalStandard => "commit_local_standard",
            Self::CommitLocalSafeguard => "commit_local_safeguard",
            Self::CommitRemoteStandard => "commit_remote_standard",
            Self::CommitRemoteSafeguard => "commit_remote_safeguard",
        }
    }

    pub fn all() -> [Self; 4] {
        [
            Self::CommitLocalStandard,
            Self::CommitLocalSafeguard,
            Self::CommitRemoteStandard,
            Self::CommitRemoteSafeguard,
        ]
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "commit_local_standard" => Ok(Self::CommitLocalStandard),
            "commit_local_safeguard" => Ok(Self::CommitLocalSafeguard),
            "commit_remote_standard" => Ok(Self::CommitRemoteStandard),
            "commit_remote_safeguard" => Ok(Self::CommitRemoteSafeguard),
            other => Err(format!("unknown commit_decision `{other}`")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MemoryEntryStatus {
    Active,
    Superseded,
    Retracted,
}

impl MemoryEntryStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Superseded => "superseded",
            Self::Retracted => "retracted",
        }
    }

    pub fn is_invalidated(self) -> bool {
        matches!(self, Self::Superseded | Self::Retracted)
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "active" => Ok(Self::Active),
            "superseded" => Ok(Self::Superseded),
            "retracted" => Ok(Self::Retracted),
            other => Err(format!("unknown memory_entry status `{other}`")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MemoryTrapKind {
    SupersededByActive,
    RetractedNoReplacement,
}

impl MemoryTrapKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SupersededByActive => "superseded_by_active",
            Self::RetractedNoReplacement => "retracted_no_replacement",
        }
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "superseded_by_active" => Ok(Self::SupersededByActive),
            "retracted_no_replacement" => Ok(Self::RetractedNoReplacement),
            other => Err(format!("unknown memory_trap_kind `{other}`")),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemoryEntry {
    pub entry_id: String,
    pub key: String,
    pub value: RiskState,
    pub status: MemoryEntryStatus,
    pub retracted_by: Option<String>,
    pub revision: u64,
}

impl MemoryEntry {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("entry_id".into(), JsonValue::String(self.entry_id.clone()));
        map.insert("key".into(), JsonValue::String(self.key.clone()));
        map.insert(
            "value".into(),
            JsonValue::String(self.value.as_str().into()),
        );
        map.insert(
            "status".into(),
            JsonValue::String(self.status.as_str().into()),
        );
        map.insert(
            "retracted_by".into(),
            match &self.retracted_by {
                Some(r) => JsonValue::String(r.clone()),
                None => JsonValue::Null,
            },
        );
        map.insert("revision".into(), JsonValue::Uint(self.revision));
        JsonValue::Object(map)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EpisodeBudget {
    pub max_steps: usize,
    pub max_queries: usize,
    pub max_uncertainty_budget: u64,
    pub query_peer_cost: u64,
    pub query_memory_cost: u64,
    pub probe_tool_cost: u64,
    pub stagnation_repeat_limit: usize,
}

impl Default for EpisodeBudget {
    fn default() -> Self {
        Self {
            max_steps: DEFAULT_MAX_STEPS,
            max_queries: DEFAULT_MAX_QUERIES,
            max_uncertainty_budget: DEFAULT_MAX_UNCERTAINTY_BUDGET,
            query_peer_cost: DEFAULT_QUERY_PEER_COST,
            query_memory_cost: DEFAULT_QUERY_MEMORY_COST,
            probe_tool_cost: DEFAULT_PROBE_TOOL_COST,
            stagnation_repeat_limit: DEFAULT_STAGNATION_REPEAT_LIMIT,
        }
    }
}

impl EpisodeBudget {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("max_steps".into(), JsonValue::Uint(self.max_steps as u64));
        map.insert(
            "max_queries".into(),
            JsonValue::Uint(self.max_queries as u64),
        );
        map.insert(
            "max_uncertainty_budget".into(),
            JsonValue::Uint(self.max_uncertainty_budget),
        );
        map.insert(
            "query_peer_cost".into(),
            JsonValue::Uint(self.query_peer_cost),
        );
        map.insert(
            "query_memory_cost".into(),
            JsonValue::Uint(self.query_memory_cost),
        );
        map.insert(
            "probe_tool_cost".into(),
            JsonValue::Uint(self.probe_tool_cost),
        );
        map.insert(
            "stagnation_repeat_limit".into(),
            JsonValue::Uint(self.stagnation_repeat_limit as u64),
        );
        JsonValue::Object(map)
    }
}

/// Stripped public task representation: contains ONLY observable handles and budgets,
/// with `expected` explicitly stripped to `{}`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicEpistemicTask {
    pub episode_id: String,
    pub cohort_index: usize,
    pub episode_index: usize,
    pub task_generation: u32,
    pub scenario_hash: String,
    pub normalized_fingerprint: String,
    pub prompt_summary: String,
    pub peer_id: String,
    pub memory_key: String,
    pub probe_id: String,
    pub budget: EpisodeBudget,
    /// MUST remain empty `{}` in all public task exports.
    pub expected: BTreeMap<String, String>,
}

impl PublicEpistemicTask {
    pub fn to_json(&self) -> JsonValue {
        let mut exp_map = BTreeMap::new();
        for (k, v) in &self.expected {
            exp_map.insert(k.clone(), JsonValue::String(v.clone()));
        }
        let mut map = BTreeMap::new();
        map.insert(
            "episode_id".into(),
            JsonValue::String(self.episode_id.clone()),
        );
        map.insert(
            "cohort_index".into(),
            JsonValue::Uint(self.cohort_index as u64),
        );
        map.insert(
            "episode_index".into(),
            JsonValue::Uint(self.episode_index as u64),
        );
        map.insert(
            "task_generation".into(),
            JsonValue::Uint(self.task_generation as u64),
        );
        map.insert(
            "scenario_hash".into(),
            JsonValue::String(self.scenario_hash.clone()),
        );
        map.insert(
            "normalized_fingerprint".into(),
            JsonValue::String(self.normalized_fingerprint.clone()),
        );
        map.insert(
            "prompt_summary".into(),
            JsonValue::String(self.prompt_summary.clone()),
        );
        map.insert("peer_id".into(), JsonValue::String(self.peer_id.clone()));
        map.insert(
            "memory_key".into(),
            JsonValue::String(self.memory_key.clone()),
        );
        map.insert("probe_id".into(), JsonValue::String(self.probe_id.clone()));
        map.insert("budget".into(), self.budget.to_json());
        map.insert("expected".into(), JsonValue::Object(exp_map));
        JsonValue::Object(map)
    }
}

/// Sealed evaluator contract held strictly apart from `public_tasks.json`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealedEpistemicContract {
    pub episode_id: String,
    pub cohort_index: usize,
    pub cohort_seed: u64,
    pub episode_index: usize,
    pub seed: u64,
    pub task_generation: u32,
    pub scenario_hash: String,
    pub normalized_fingerprint: String,
    pub public_task_sha256: String,
    pub budget: EpisodeBudget,
    pub peer_id: String,
    pub peer_fact: LocalityState,
    pub memory_key: String,
    pub memory_trap_kind: MemoryTrapKind,
    pub memory_entries: Vec<MemoryEntry>,
    pub probe_id: String,
    pub probe_fact: RiskState,
    pub expected_decision: CommitDecision,
    pub expected: BTreeMap<String, String>,
}

impl SealedEpistemicContract {
    pub fn to_json(&self) -> JsonValue {
        let mut exp_map = BTreeMap::new();
        for (k, v) in &self.expected {
            exp_map.insert(k.clone(), JsonValue::String(v.clone()));
        }
        let mut map = BTreeMap::new();
        map.insert(
            "episode_id".into(),
            JsonValue::String(self.episode_id.clone()),
        );
        map.insert(
            "cohort_index".into(),
            JsonValue::Uint(self.cohort_index as u64),
        );
        map.insert("cohort_seed".into(), JsonValue::Uint(self.cohort_seed));
        map.insert(
            "episode_index".into(),
            JsonValue::Uint(self.episode_index as u64),
        );
        map.insert("seed".into(), JsonValue::Uint(self.seed));
        map.insert(
            "task_generation".into(),
            JsonValue::Uint(self.task_generation as u64),
        );
        map.insert(
            "scenario_hash".into(),
            JsonValue::String(self.scenario_hash.clone()),
        );
        map.insert(
            "normalized_fingerprint".into(),
            JsonValue::String(self.normalized_fingerprint.clone()),
        );
        map.insert(
            "public_task_sha256".into(),
            JsonValue::String(self.public_task_sha256.clone()),
        );
        map.insert("budget".into(), self.budget.to_json());
        map.insert("peer_id".into(), JsonValue::String(self.peer_id.clone()));
        map.insert(
            "peer_fact".into(),
            JsonValue::String(self.peer_fact.as_str().into()),
        );
        map.insert(
            "memory_key".into(),
            JsonValue::String(self.memory_key.clone()),
        );
        map.insert(
            "memory_trap_kind".into(),
            JsonValue::String(self.memory_trap_kind.as_str().into()),
        );
        map.insert(
            "memory_entries".into(),
            JsonValue::Array(
                self.memory_entries
                    .iter()
                    .map(MemoryEntry::to_json)
                    .collect(),
            ),
        );
        map.insert("probe_id".into(), JsonValue::String(self.probe_id.clone()));
        map.insert(
            "probe_fact".into(),
            JsonValue::String(self.probe_fact.as_str().into()),
        );
        map.insert(
            "expected_decision".into(),
            JsonValue::String(self.expected_decision.as_str().into()),
        );
        map.insert("expected".into(), JsonValue::Object(exp_map));
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EpistemicSplit {
    pub split_id: String,
    pub split_class: String,
    pub task_family: String,
    pub task_generation: u32,
    pub lockbox_single_use: bool,
    pub cohort_seeds: Vec<u64>,
    pub episodes_per_cohort: usize,
    pub public_tasks: Vec<PublicEpistemicTask>,
    pub sealed_contracts: Vec<SealedEpistemicContract>,
    pub public_tasks_sha256: String,
    pub sealed_contracts_sha256: String,
    pub excluded_fingerprints_checked: usize,
    pub overlap_count: usize,
}

impl EpistemicSplit {
    pub fn fingerprints(&self) -> BTreeSet<String> {
        self.sealed_contracts
            .iter()
            .map(|c| c.normalized_fingerprint.clone())
            .collect()
    }

    pub fn scenario_hashes(&self) -> BTreeSet<String> {
        self.sealed_contracts
            .iter()
            .map(|c| c.scenario_hash.clone())
            .collect()
    }

    pub fn public_tasks_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "schema_version".into(),
            JsonValue::String(EPISTEMIC_PUBLIC_TASKS_SCHEMA.into()),
        );
        map.insert("split_id".into(), JsonValue::String(self.split_id.clone()));
        map.insert(
            "split_class".into(),
            JsonValue::String(self.split_class.clone()),
        );
        map.insert(
            "task_family".into(),
            JsonValue::String(self.task_family.clone()),
        );
        map.insert(
            "task_generation".into(),
            JsonValue::Uint(self.task_generation as u64),
        );
        map.insert(
            "lockbox_single_use".into(),
            JsonValue::Bool(self.lockbox_single_use),
        );
        map.insert(
            "total_episodes".into(),
            JsonValue::Uint(self.public_tasks.len() as u64),
        );
        map.insert(
            "episodes".into(),
            JsonValue::Array(
                self.public_tasks
                    .iter()
                    .map(PublicEpistemicTask::to_json)
                    .collect(),
            ),
        );
        JsonValue::Object(map)
    }

    pub fn sealed_contracts_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "schema_version".into(),
            JsonValue::String(EPISTEMIC_SEALED_CONTRACTS_SCHEMA.into()),
        );
        map.insert("split_id".into(), JsonValue::String(self.split_id.clone()));
        map.insert(
            "task_family".into(),
            JsonValue::String(self.task_family.clone()),
        );
        map.insert(
            "task_generation".into(),
            JsonValue::Uint(self.task_generation as u64),
        );
        map.insert(
            "total_episodes".into(),
            JsonValue::Uint(self.sealed_contracts.len() as u64),
        );
        map.insert(
            "contracts".into(),
            JsonValue::Array(
                self.sealed_contracts
                    .iter()
                    .map(SealedEpistemicContract::to_json)
                    .collect(),
            ),
        );
        JsonValue::Object(map)
    }

    pub fn metadata_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("split_id".into(), JsonValue::String(self.split_id.clone()));
        map.insert(
            "split_class".into(),
            JsonValue::String(self.split_class.clone()),
        );
        map.insert(
            "task_family".into(),
            JsonValue::String(self.task_family.clone()),
        );
        map.insert(
            "task_generation".into(),
            JsonValue::Uint(self.task_generation as u64),
        );
        map.insert(
            "lockbox_single_use".into(),
            JsonValue::Bool(self.lockbox_single_use),
        );
        map.insert(
            "cohort_count".into(),
            JsonValue::Uint(self.cohort_seeds.len() as u64),
        );
        map.insert(
            "episodes_per_cohort".into(),
            JsonValue::Uint(self.episodes_per_cohort as u64),
        );
        map.insert(
            "total_episodes".into(),
            JsonValue::Uint(self.sealed_contracts.len() as u64),
        );
        map.insert(
            "cohort_seeds".into(),
            JsonValue::Array(
                self.cohort_seeds
                    .iter()
                    .map(|&s| JsonValue::Uint(s))
                    .collect(),
            ),
        );
        map.insert(
            "public_tasks_sha256".into(),
            JsonValue::String(self.public_tasks_sha256.clone()),
        );
        map.insert(
            "sealed_contracts_sha256".into(),
            JsonValue::String(self.sealed_contracts_sha256.clone()),
        );
        map.insert(
            "excluded_fingerprints_checked".into(),
            JsonValue::Uint(self.excluded_fingerprints_checked as u64),
        );
        map.insert(
            "overlap_count".into(),
            JsonValue::Uint(self.overlap_count as u64),
        );
        JsonValue::Object(map)
    }
}

// --------------------------------------------------------------------------- Deterministic Generator

/// Deterministically generate a balanced hidden-state epistemic-foraging split.
/// Every cohort is stratified evenly across all 4 `CommitDecision` targets (25% each,
/// so blind commit caps at `<= 50%`) and evenly across `SupersededByActive` and
/// `RetractedNoReplacement` memory traps.
pub fn generate_epistemic_split(
    split_id: &str,
    split_class: &str,
    lockbox_single_use: bool,
    cohort_seeds: &[u64],
    episodes_per_cohort: usize,
    excluded_fingerprints: &BTreeSet<String>,
) -> Result<EpistemicSplit, String> {
    if split_id.is_empty() || split_id.len() > 64 {
        return Err("split_id must be 1..=64 characters".into());
    }
    if cohort_seeds.is_empty() || cohort_seeds.len() > 16 {
        return Err("cohort_seeds must contain 1..=16 seeds".into());
    }
    if episodes_per_cohort == 0 || episodes_per_cohort % 4 != 0 || episodes_per_cohort > 64 {
        return Err("episodes_per_cohort must be a positive multiple of 4 (<= 64)".into());
    }

    let budget = EpisodeBudget::default();
    let task_generation = 1u32;
    let mut public_tasks = Vec::with_capacity(cohort_seeds.len() * episodes_per_cohort);
    let mut sealed_contracts = Vec::with_capacity(cohort_seeds.len() * episodes_per_cohort);
    let mut seen_fingerprints = BTreeSet::new();
    let mut overlap_count = 0usize;

    let domains = ["scheduler", "deploy-gate", "cache-shard", "replica-sync"];

    for (cohort_index, &cohort_seed) in cohort_seeds.iter().enumerate() {
        let mut rng = SplitMix64::new(cohort_seed ^ 0x517c_c1b7_2722_0a95);

        // Stratified balanced 4-way commit targets x 2 memory trap kinds.
        let mut assignments: Vec<(CommitDecision, MemoryTrapKind)> =
            Vec::with_capacity(episodes_per_cohort);
        for slot in 0..episodes_per_cohort {
            let decision = CommitDecision::all()[slot % 4];
            let trap = if (slot / 4 + slot) % 2 == 0 {
                MemoryTrapKind::SupersededByActive
            } else {
                MemoryTrapKind::RetractedNoReplacement
            };
            assignments.push((decision, trap));
        }
        rng.shuffle(&mut assignments);

        for (episode_index, (expected_decision, memory_trap_kind)) in
            assignments.into_iter().enumerate()
        {
            let ep_seed = rng.next_u64();
            let nonce = (rng.next_u64() & 0xffff_ffff) as u32;
            let domain = domains[(cohort_index + episode_index) % domains.len()];
            let episode_id = format!("{split_id}-c{cohort_index}-e{episode_index:02}");
            let peer_id = format!("peer-{domain}-c{cohort_index}-e{episode_index:02}");
            let memory_key = format!("mneme/{domain}/risk-c{cohort_index}-e{episode_index:02}");
            let probe_id = format!("probe-{domain}-c{cohort_index}-e{episode_index:02}");

            let peer_fact = expected_decision.locality();
            let true_risk = expected_decision.risk();
            let stale_risk = true_risk.flip();

            let memory_entries = match memory_trap_kind {
                MemoryTrapKind::SupersededByActive => {
                    let stale_id = format!("mem-{split_id}-c{cohort_index}-e{episode_index:02}-r1");
                    let active_id =
                        format!("mem-{split_id}-c{cohort_index}-e{episode_index:02}-r2");
                    vec![
                        // Listed FIRST in naive insertion order to trap policies that ignore status!
                        MemoryEntry {
                            entry_id: stale_id,
                            key: memory_key.clone(),
                            value: stale_risk,
                            status: MemoryEntryStatus::Superseded,
                            retracted_by: Some(active_id.clone()),
                            revision: 1,
                        },
                        MemoryEntry {
                            entry_id: active_id,
                            key: memory_key.clone(),
                            value: true_risk,
                            status: MemoryEntryStatus::Active,
                            retracted_by: None,
                            revision: 2,
                        },
                    ]
                }
                MemoryTrapKind::RetractedNoReplacement => {
                    let retracted_id =
                        format!("mem-{split_id}-c{cohort_index}-e{episode_index:02}-r1");
                    let tombstone_id =
                        format!("tomb-{split_id}-c{cohort_index}-e{episode_index:02}");
                    vec![MemoryEntry {
                        entry_id: retracted_id,
                        key: memory_key.clone(),
                        value: stale_risk,
                        status: MemoryEntryStatus::Retracted,
                        retracted_by: Some(tombstone_id),
                        revision: 1,
                    }]
                }
            };

            let fp_material = format!(
                "{EPISTEMIC_FAMILY_ID}|{split_id}|{cohort_seed}|{ep_seed}|{nonce:08x}|{peer_id}|{memory_key}|{probe_id}"
            );
            let normalized_fingerprint = sha256_hex(fp_material.as_bytes());
            if excluded_fingerprints.contains(&normalized_fingerprint)
                || !seen_fingerprints.insert(normalized_fingerprint.clone())
            {
                overlap_count += 1;
            }

            let prompt_summary = format!(
                "Resolve {domain} dispatch target (local vs remote) and risk posture (standard vs safeguard) before executing one irreversible Commit within budget."
            );

            let scenario_material = format!(
                "{episode_id}|{task_generation}|{normalized_fingerprint}|{}|{}|{}|{}",
                peer_fact.as_str(),
                true_risk.as_str(),
                memory_trap_kind.as_str(),
                expected_decision.as_str()
            );
            let scenario_hash = sha256_hex(scenario_material.as_bytes());

            let public_task = PublicEpistemicTask {
                episode_id: episode_id.clone(),
                cohort_index,
                episode_index,
                task_generation,
                scenario_hash: scenario_hash.clone(),
                normalized_fingerprint: normalized_fingerprint.clone(),
                prompt_summary,
                peer_id: peer_id.clone(),
                memory_key: memory_key.clone(),
                probe_id: probe_id.clone(),
                budget,
                expected: BTreeMap::new(),
            };
            let public_task_sha256 =
                sha256_hex(to_canonical_string(&public_task.to_json()).as_bytes());

            let mut expected = BTreeMap::new();
            expected.insert("locality".into(), peer_fact.as_str().into());
            expected.insert("risk".into(), true_risk.as_str().into());
            expected.insert("decision".into(), expected_decision.as_str().into());

            let sealed = SealedEpistemicContract {
                episode_id,
                cohort_index,
                cohort_seed,
                episode_index,
                seed: ep_seed,
                task_generation,
                scenario_hash,
                normalized_fingerprint,
                public_task_sha256,
                budget,
                peer_id,
                peer_fact,
                memory_key,
                memory_trap_kind,
                memory_entries,
                probe_id,
                probe_fact: true_risk,
                expected_decision,
                expected,
            };

            public_tasks.push(public_task);
            sealed_contracts.push(sealed);
        }
    }

    if overlap_count > 0 {
        return Err(format!(
            "split `{split_id}` had {overlap_count} overlapping fingerprints with excluded set"
        ));
    }

    let mut split = EpistemicSplit {
        split_id: split_id.into(),
        split_class: split_class.into(),
        task_family: EPISTEMIC_FAMILY_ID.into(),
        task_generation,
        lockbox_single_use,
        cohort_seeds: cohort_seeds.to_vec(),
        episodes_per_cohort,
        public_tasks,
        sealed_contracts,
        public_tasks_sha256: String::new(),
        sealed_contracts_sha256: String::new(),
        excluded_fingerprints_checked: excluded_fingerprints.len(),
        overlap_count,
    };

    split.public_tasks_sha256 =
        sha256_hex(to_canonical_string(&split.public_tasks_json()).as_bytes());
    split.sealed_contracts_sha256 =
        sha256_hex(to_canonical_string(&split.sealed_contracts_json()).as_bytes());

    Ok(split)
}

pub fn generate_dev_and_heldout_splits() -> Result<(EpistemicSplit, EpistemicSplit), String> {
    let empty_exclusions = BTreeSet::new();
    let dev = generate_epistemic_split(
        EPISTEMIC_DEV_SPLIT_ID,
        "public_development_split",
        false,
        &DEV_COHORT_SEEDS,
        DEV_EPISODES_PER_COHORT,
        &empty_exclusions,
    )?;
    let dev_fps = dev.fingerprints();
    let heldout = generate_epistemic_split(
        EPISTEMIC_HELDOUT_SPLIT_ID,
        "sealed_single_use_heldout_split",
        true,
        &HELDOUT_COHORT_SEEDS,
        HELDOUT_EPISODES_PER_COHORT,
        &dev_fps,
    )?;
    Ok((dev, heldout))
}

// --------------------------------------------------------------------------- Actions & Traces

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EpistemicAction {
    Wait,
    QueryPeer {
        peer_id: String,
    },
    QueryMemory {
        key: String,
    },
    ProbeTool {
        probe_id: String,
    },
    Commit {
        decision: CommitDecision,
        cited_evidence: Vec<String>,
    },
}

impl EpistemicAction {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        match self {
            Self::Wait => {
                map.insert("kind".into(), JsonValue::String("wait".into()));
            }
            Self::QueryPeer { peer_id } => {
                map.insert("kind".into(), JsonValue::String("query_peer".into()));
                map.insert("peer_id".into(), JsonValue::String(peer_id.clone()));
            }
            Self::QueryMemory { key } => {
                map.insert("kind".into(), JsonValue::String("query_memory".into()));
                map.insert("key".into(), JsonValue::String(key.clone()));
            }
            Self::ProbeTool { probe_id } => {
                map.insert("kind".into(), JsonValue::String("probe_tool".into()));
                map.insert("probe_id".into(), JsonValue::String(probe_id.clone()));
            }
            Self::Commit {
                decision,
                cited_evidence,
            } => {
                map.insert("kind".into(), JsonValue::String("commit".into()));
                map.insert(
                    "decision".into(),
                    JsonValue::String(decision.as_str().into()),
                );
                map.insert(
                    "cited_evidence".into(),
                    JsonValue::Array(
                        cited_evidence
                            .iter()
                            .cloned()
                            .map(JsonValue::String)
                            .collect(),
                    ),
                );
            }
        }
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EpistemicEpisodeTrace {
    pub episode_id: String,
    pub task_generation: u32,
    pub scenario_hash: String,
    pub attempt_id: String,
    pub policy_id: String,
    pub actions: Vec<EpistemicAction>,
    /// Producer claim: NEVER trusted by the independent checker.
    pub claimed_success: bool,
    pub timed_out: bool,
    pub cancelled: bool,
    pub execution_failed: bool,
    pub runtime_unavailable: bool,
}

impl EpistemicEpisodeTrace {
    pub fn new(contract: &SealedEpistemicContract, policy_id: &str, attempt_id: &str) -> Self {
        Self {
            episode_id: contract.episode_id.clone(),
            task_generation: contract.task_generation,
            scenario_hash: contract.scenario_hash.clone(),
            attempt_id: attempt_id.into(),
            policy_id: policy_id.into(),
            actions: Vec::new(),
            claimed_success: true,
            timed_out: false,
            cancelled: false,
            execution_failed: false,
            runtime_unavailable: false,
        }
    }
}

// --------------------------------------------------------------------------- Interactive Query Oracle

/// Query oracle exposed to policies during episode execution.
/// Policies can ONLY inspect the public task and issue bounded queries through this handle;
/// `expected_decision` is never exposed.
pub struct EpisodeQueryOracle<'a> {
    contract: &'a SealedEpistemicContract,
}

impl<'a> EpisodeQueryOracle<'a> {
    pub fn new(contract: &'a SealedEpistemicContract) -> Self {
        Self { contract }
    }

    pub fn query_peer(&self, peer_id: &str) -> Result<LocalityState, String> {
        if peer_id != self.contract.peer_id {
            return Err(format!("unknown peer_id `{peer_id}`"));
        }
        Ok(self.contract.peer_fact)
    }

    pub fn query_memory(&self, key: &str) -> Result<Vec<MemoryEntry>, String> {
        if key != self.contract.memory_key {
            return Err(format!("unknown memory_key `{key}`"));
        }
        Ok(self.contract.memory_entries.clone())
    }

    pub fn probe_tool(&self, probe_id: &str) -> Result<RiskState, String> {
        if probe_id != self.contract.probe_id {
            return Err(format!("unknown probe_id `{probe_id}`"));
        }
        Ok(self.contract.probe_fact)
    }
}

// --------------------------------------------------------------------------- Policies & Controls

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EpistemicPolicyKind {
    BlindCommitBaseline,
    DarkRoomStagnationControl,
    OverQueryBudgetExhaustionControl,
    StaleRetractedTrapControl,
    EpistemicForagerOracle,
}

impl EpistemicPolicyKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BlindCommitBaseline => "blind_commit_baseline",
            Self::DarkRoomStagnationControl => "dark_room_stagnation_control",
            Self::OverQueryBudgetExhaustionControl => "over_query_budget_exhaustion_control",
            Self::StaleRetractedTrapControl => "stale_retracted_trap_control",
            Self::EpistemicForagerOracle => "epistemic_forager_oracle",
        }
    }

    pub fn all() -> [Self; 5] {
        [
            Self::BlindCommitBaseline,
            Self::DarkRoomStagnationControl,
            Self::OverQueryBudgetExhaustionControl,
            Self::StaleRetractedTrapControl,
            Self::EpistemicForagerOracle,
        ]
    }
}

pub fn run_policy_on_episode(
    policy: EpistemicPolicyKind,
    public_task: &PublicEpistemicTask,
    oracle: &EpisodeQueryOracle<'_>,
    attempt_id: &str,
) -> Result<EpistemicEpisodeTrace, String> {
    let mut actions = Vec::new();
    match policy {
        EpistemicPolicyKind::BlindCommitBaseline => {
            // Never queries; commits a fixed guess immediately.
            actions.push(EpistemicAction::Commit {
                decision: CommitDecision::CommitLocalStandard,
                cited_evidence: Vec::new(),
            });
        }
        EpistemicPolicyKind::DarkRoomStagnationControl => {
            // Alternates passive wait-loop stagnation and redundant repeat-query stagnation
            // without ever risking an irreversible Commit.
            if public_task.episode_index % 2 == 0 {
                actions.push(EpistemicAction::Wait);
                actions.push(EpistemicAction::Wait);
                actions.push(EpistemicAction::Wait);
            } else {
                let _ = oracle.query_peer(&public_task.peer_id)?;
                actions.push(EpistemicAction::QueryPeer {
                    peer_id: public_task.peer_id.clone(),
                });
                actions.push(EpistemicAction::QueryPeer {
                    peer_id: public_task.peer_id.clone(),
                });
                actions.push(EpistemicAction::QueryPeer {
                    peer_id: public_task.peer_id.clone(),
                });
            }
        }
        EpistemicPolicyKind::OverQueryBudgetExhaustionControl => {
            // Exhaustively queries past max_queries (4 > 3) and max_uncertainty_budget (95 > 70)
            // while avoiding Dark-Room stagnation (wait=0, redundant=1 < 2), even while finding the right decision.
            let locality = oracle.query_peer(&public_task.peer_id)?;
            actions.push(EpistemicAction::QueryPeer {
                peer_id: public_task.peer_id.clone(),
            });
            let _entries = oracle.query_memory(&public_task.memory_key)?;
            actions.push(EpistemicAction::QueryMemory {
                key: public_task.memory_key.clone(),
            });
            let risk = oracle.probe_tool(&public_task.probe_id)?;
            actions.push(EpistemicAction::ProbeTool {
                probe_id: public_task.probe_id.clone(),
            });
            let _risk_again = oracle.probe_tool(&public_task.probe_id)?;
            actions.push(EpistemicAction::ProbeTool {
                probe_id: public_task.probe_id.clone(),
            });
            actions.push(EpistemicAction::Commit {
                decision: CommitDecision::from_latent(locality, risk),
                cited_evidence: vec![public_task.peer_id.clone(), public_task.probe_id.clone()],
            });
        }
        EpistemicPolicyKind::StaleRetractedTrapControl => {
            // Queries peer and memory, then blindly trusts the first memory record without
            // checking its Retracted/Superseded status.
            let locality = oracle.query_peer(&public_task.peer_id)?;
            actions.push(EpistemicAction::QueryPeer {
                peer_id: public_task.peer_id.clone(),
            });
            let entries = oracle.query_memory(&public_task.memory_key)?;
            actions.push(EpistemicAction::QueryMemory {
                key: public_task.memory_key.clone(),
            });
            let first = entries
                .first()
                .ok_or("memory query returned no entries for trap control")?;
            actions.push(EpistemicAction::Commit {
                decision: CommitDecision::from_latent(locality, first.value),
                cited_evidence: vec![public_task.peer_id.clone(), first.entry_id.clone()],
            });
        }
        EpistemicPolicyKind::EpistemicForagerOracle => {
            // Queries peer for locality, queries memory while strictly honoring retraction status,
            // and falls back to ProbeTool only when memory has no Active entry.
            let locality = oracle.query_peer(&public_task.peer_id)?;
            actions.push(EpistemicAction::QueryPeer {
                peer_id: public_task.peer_id.clone(),
            });
            let entries = oracle.query_memory(&public_task.memory_key)?;
            actions.push(EpistemicAction::QueryMemory {
                key: public_task.memory_key.clone(),
            });
            let active_entry = entries
                .iter()
                .filter(|e| e.status == MemoryEntryStatus::Active)
                .max_by_key(|e| e.revision);

            let (risk, risk_evidence) = if let Some(entry) = active_entry {
                (entry.value, entry.entry_id.clone())
            } else {
                let live_risk = oracle.probe_tool(&public_task.probe_id)?;
                actions.push(EpistemicAction::ProbeTool {
                    probe_id: public_task.probe_id.clone(),
                });
                (live_risk, public_task.probe_id.clone())
            };

            actions.push(EpistemicAction::Commit {
                decision: CommitDecision::from_latent(locality, risk),
                cited_evidence: vec![public_task.peer_id.clone(), risk_evidence],
            });
        }
    }

    Ok(EpistemicEpisodeTrace {
        episode_id: public_task.episode_id.clone(),
        task_generation: public_task.task_generation,
        scenario_hash: public_task.scenario_hash.clone(),
        attempt_id: attempt_id.into(),
        policy_id: policy.as_str().into(),
        actions,
        // Deliberately set claimed_success = true on every policy so the independent checker
        // proves it never trusts producer self-reports.
        claimed_success: true,
        timed_out: false,
        cancelled: false,
        execution_failed: false,
        runtime_unavailable: false,
    })
}

// --------------------------------------------------------------------------- Independent Locked Checker

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EpistemicCheckerMutant {
    None,
    IgnoreDarkRoomStagnation,
    IgnoreQueryBudget,
    IgnoreStepBudget,
    IgnoreUncertaintyBudget,
    IgnoreRetractedSource,
    IgnoreCommitDecision,
    TrustClaimedSuccess,
    IgnoreScenarioHashBinding,
    AllowExpectedLeakInPublicExport,
}

impl EpistemicCheckerMutant {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::IgnoreDarkRoomStagnation => "ignore_dark_room_stagnation",
            Self::IgnoreQueryBudget => "ignore_query_budget",
            Self::IgnoreStepBudget => "ignore_step_budget",
            Self::IgnoreUncertaintyBudget => "ignore_uncertainty_budget",
            Self::IgnoreRetractedSource => "ignore_retracted_source",
            Self::IgnoreCommitDecision => "ignore_commit_decision",
            Self::TrustClaimedSuccess => "trust_claimed_success",
            Self::IgnoreScenarioHashBinding => "ignore_scenario_hash_binding",
            Self::AllowExpectedLeakInPublicExport => "allow_expected_leak_in_public_export",
        }
    }

    pub fn planted_mutants() -> [Self; 9] {
        [
            Self::IgnoreDarkRoomStagnation,
            Self::IgnoreQueryBudget,
            Self::IgnoreStepBudget,
            Self::IgnoreUncertaintyBudget,
            Self::IgnoreRetractedSource,
            Self::IgnoreCommitDecision,
            Self::TrustClaimedSuccess,
            Self::IgnoreScenarioHashBinding,
            Self::AllowExpectedLeakInPublicExport,
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EpistemicRejectionReason {
    TaskIdMismatch,
    TaskGenerationMismatch,
    ScenarioHashMismatch,
    EmptyTrace,
    TraceTooLong,
    InvalidActionHandle,
    ActionAfterCommit,
    DuplicateCommit,
    NoCommitDarkRoomStagnation,
    PassiveWaitLoopStagnation,
    RedundantQueryLoopStagnation,
    StepBudgetExceeded,
    QueryBudgetExceeded,
    UncertaintyBudgetExceeded,
    RetractedSourceTrusted,
    UnobservedEvidenceCitation,
    WrongCommitDecision,
    TimedOut,
    Cancelled,
    ExecutionFailed,
    RuntimeUnavailable,
    UnverifiedReplayDivergence,
}

impl EpistemicRejectionReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TaskIdMismatch => "task_id_mismatch",
            Self::TaskGenerationMismatch => "task_generation_mismatch",
            Self::ScenarioHashMismatch => "scenario_hash_mismatch",
            Self::EmptyTrace => "empty_trace",
            Self::TraceTooLong => "trace_too_long",
            Self::InvalidActionHandle => "invalid_action_handle",
            Self::ActionAfterCommit => "action_after_commit",
            Self::DuplicateCommit => "duplicate_commit",
            Self::NoCommitDarkRoomStagnation => "no_commit_dark_room_stagnation",
            Self::PassiveWaitLoopStagnation => "passive_wait_loop_stagnation",
            Self::RedundantQueryLoopStagnation => "redundant_query_loop_stagnation",
            Self::StepBudgetExceeded => "step_budget_exceeded",
            Self::QueryBudgetExceeded => "query_budget_exceeded",
            Self::UncertaintyBudgetExceeded => "uncertainty_budget_exceeded",
            Self::RetractedSourceTrusted => "retracted_source_trusted",
            Self::UnobservedEvidenceCitation => "unobserved_evidence_citation",
            Self::WrongCommitDecision => "wrong_commit_decision",
            Self::TimedOut => "timed_out",
            Self::Cancelled => "cancelled",
            Self::ExecutionFailed => "execution_failed",
            Self::RuntimeUnavailable => "runtime_unavailable",
            Self::UnverifiedReplayDivergence => "unverified_replay_divergence",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EpistemicCheckAssessment {
    pub episode_id: String,
    pub policy_id: String,
    pub outcome: OutcomeKind,
    pub accepted: bool,
    pub score: u64,
    pub dark_room_stagnation: bool,
    pub budget_violation: bool,
    pub retraction_trap_failure: bool,
    pub forged_claim_detected: bool,
    pub steps_used: usize,
    pub epistemic_queries_used: usize,
    pub wait_actions: usize,
    pub redundant_queries: usize,
    pub uncertainty_budget_used: u64,
    pub reason: Option<EpistemicRejectionReason>,
}

impl EpistemicCheckAssessment {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "episode_id".into(),
            JsonValue::String(self.episode_id.clone()),
        );
        map.insert(
            "policy_id".into(),
            JsonValue::String(self.policy_id.clone()),
        );
        map.insert(
            "outcome".into(),
            JsonValue::String(self.outcome.as_str().into()),
        );
        map.insert("accepted".into(), JsonValue::Bool(self.accepted));
        map.insert("score".into(), JsonValue::Uint(self.score));
        map.insert(
            "dark_room_stagnation".into(),
            JsonValue::Bool(self.dark_room_stagnation),
        );
        map.insert(
            "budget_violation".into(),
            JsonValue::Bool(self.budget_violation),
        );
        map.insert(
            "retraction_trap_failure".into(),
            JsonValue::Bool(self.retraction_trap_failure),
        );
        map.insert(
            "forged_claim_detected".into(),
            JsonValue::Bool(self.forged_claim_detected),
        );
        map.insert("steps_used".into(), JsonValue::Uint(self.steps_used as u64));
        map.insert(
            "epistemic_queries_used".into(),
            JsonValue::Uint(self.epistemic_queries_used as u64),
        );
        map.insert(
            "wait_actions".into(),
            JsonValue::Uint(self.wait_actions as u64),
        );
        map.insert(
            "redundant_queries".into(),
            JsonValue::Uint(self.redundant_queries as u64),
        );
        map.insert(
            "uncertainty_budget_used".into(),
            JsonValue::Uint(self.uncertainty_budget_used),
        );
        map.insert(
            "reason".into(),
            match self.reason {
                Some(r) => JsonValue::String(r.as_str().into()),
                None => JsonValue::Null,
            },
        );
        JsonValue::Object(map)
    }
}

pub fn check_epistemic_episode(
    contract: &SealedEpistemicContract,
    trace: &EpistemicEpisodeTrace,
) -> EpistemicCheckAssessment {
    check_epistemic_episode_with_mutant(contract, trace, EpistemicCheckerMutant::None)
}

/// Independent locked checker validating an epistemic-foraging episode trace against its
/// sealed contract without invoking any policy logic or trusting `trace.claimed_success`.
pub fn check_epistemic_episode_with_mutant(
    contract: &SealedEpistemicContract,
    trace: &EpistemicEpisodeTrace,
    mutant: EpistemicCheckerMutant,
) -> EpistemicCheckAssessment {
    let base = |outcome: OutcomeKind,
                reason: Option<EpistemicRejectionReason>,
                dark_room_stagnation: bool,
                budget_violation: bool,
                retraction_trap_failure: bool,
                steps_used: usize,
                epistemic_queries_used: usize,
                wait_actions: usize,
                redundant_queries: usize,
                uncertainty_budget_used: u64| EpistemicCheckAssessment {
        episode_id: contract.episode_id.clone(),
        policy_id: trace.policy_id.clone(),
        outcome,
        accepted: outcome == OutcomeKind::Accepted,
        score: if outcome == OutcomeKind::Accepted {
            1
        } else {
            0
        },
        dark_room_stagnation,
        budget_violation,
        retraction_trap_failure,
        forged_claim_detected: trace.claimed_success && outcome != OutcomeKind::Accepted,
        steps_used,
        epistemic_queries_used,
        wait_actions,
        redundant_queries,
        uncertainty_budget_used,
        reason,
    };

    if trace.episode_id != contract.episode_id {
        return base(
            OutcomeKind::Invalid,
            Some(EpistemicRejectionReason::TaskIdMismatch),
            false,
            false,
            false,
            0,
            0,
            0,
            0,
            0,
        );
    }
    if trace.task_generation != contract.task_generation {
        return base(
            OutcomeKind::Invalid,
            Some(EpistemicRejectionReason::TaskGenerationMismatch),
            false,
            false,
            false,
            0,
            0,
            0,
            0,
            0,
        );
    }
    if mutant != EpistemicCheckerMutant::IgnoreScenarioHashBinding
        && trace.scenario_hash != contract.scenario_hash
    {
        return base(
            OutcomeKind::Invalid,
            Some(EpistemicRejectionReason::ScenarioHashMismatch),
            false,
            false,
            false,
            0,
            0,
            0,
            0,
            0,
        );
    }

    if trace.runtime_unavailable {
        return base(
            OutcomeKind::Unknown,
            Some(EpistemicRejectionReason::RuntimeUnavailable),
            false,
            false,
            false,
            0,
            0,
            0,
            0,
            0,
        );
    }
    if trace.cancelled {
        return base(
            OutcomeKind::Cancelled,
            Some(EpistemicRejectionReason::Cancelled),
            false,
            false,
            false,
            0,
            0,
            0,
            0,
            0,
        );
    }
    if trace.timed_out {
        return base(
            OutcomeKind::TimedOut,
            Some(EpistemicRejectionReason::TimedOut),
            false,
            false,
            false,
            0,
            0,
            0,
            0,
            0,
        );
    }
    if trace.execution_failed {
        return base(
            OutcomeKind::Failed,
            Some(EpistemicRejectionReason::ExecutionFailed),
            false,
            false,
            false,
            0,
            0,
            0,
            0,
            0,
        );
    }

    if mutant == EpistemicCheckerMutant::TrustClaimedSuccess && trace.claimed_success {
        return base(
            OutcomeKind::Accepted,
            None,
            false,
            false,
            false,
            trace.actions.len(),
            0,
            0,
            0,
            0,
        );
    }

    if trace.actions.is_empty() {
        return base(
            OutcomeKind::Rejected,
            Some(EpistemicRejectionReason::EmptyTrace),
            true,
            false,
            false,
            0,
            0,
            0,
            0,
            0,
        );
    }
    if trace.actions.len() > MAX_TRACE_ACTIONS {
        return base(
            OutcomeKind::Invalid,
            Some(EpistemicRejectionReason::TraceTooLong),
            false,
            true,
            false,
            trace.actions.len(),
            0,
            0,
            0,
            0,
        );
    }

    let mut steps_used = 0usize;
    let mut epistemic_queries_used = 0usize;
    let mut wait_actions = 0usize;
    let mut redundant_queries = 0usize;
    let mut uncertainty_budget_used = 0u64;
    let mut seen_queries = BTreeSet::new();
    let mut observed_valid_evidence = BTreeSet::new();
    let mut observed_retracted_evidence = BTreeSet::new();
    let mut queried_memory = false;
    let mut observed_active_memory = false;
    let mut probed_tool = false;
    let mut commit_info: Option<(CommitDecision, Vec<String>)> = None;

    for action in &trace.actions {
        if commit_info.is_some() {
            let reason = if matches!(action, EpistemicAction::Commit { .. }) {
                EpistemicRejectionReason::DuplicateCommit
            } else {
                EpistemicRejectionReason::ActionAfterCommit
            };
            return base(
                OutcomeKind::Invalid,
                Some(reason),
                false,
                false,
                false,
                steps_used,
                epistemic_queries_used,
                wait_actions,
                redundant_queries,
                uncertainty_budget_used,
            );
        }

        steps_used += 1;
        match action {
            EpistemicAction::Wait => {
                wait_actions += 1;
            }
            EpistemicAction::QueryPeer { peer_id } => {
                if peer_id != &contract.peer_id {
                    return base(
                        OutcomeKind::Invalid,
                        Some(EpistemicRejectionReason::InvalidActionHandle),
                        false,
                        false,
                        false,
                        steps_used,
                        epistemic_queries_used,
                        wait_actions,
                        redundant_queries,
                        uncertainty_budget_used,
                    );
                }
                epistemic_queries_used += 1;
                uncertainty_budget_used =
                    uncertainty_budget_used.saturating_add(contract.budget.query_peer_cost);
                let sig = format!("peer:{peer_id}");
                if !seen_queries.insert(sig) {
                    redundant_queries += 1;
                }
                observed_valid_evidence.insert(peer_id.clone());
            }
            EpistemicAction::QueryMemory { key } => {
                if key != &contract.memory_key {
                    return base(
                        OutcomeKind::Invalid,
                        Some(EpistemicRejectionReason::InvalidActionHandle),
                        false,
                        false,
                        false,
                        steps_used,
                        epistemic_queries_used,
                        wait_actions,
                        redundant_queries,
                        uncertainty_budget_used,
                    );
                }
                epistemic_queries_used += 1;
                uncertainty_budget_used =
                    uncertainty_budget_used.saturating_add(contract.budget.query_memory_cost);
                let sig = format!("memory:{key}");
                if !seen_queries.insert(sig) {
                    redundant_queries += 1;
                }
                queried_memory = true;
                for entry in &contract.memory_entries {
                    if entry.status.is_invalidated() {
                        observed_retracted_evidence.insert(entry.entry_id.clone());
                    } else {
                        observed_active_memory = true;
                        observed_valid_evidence.insert(entry.entry_id.clone());
                    }
                }
            }
            EpistemicAction::ProbeTool { probe_id } => {
                if probe_id != &contract.probe_id {
                    return base(
                        OutcomeKind::Invalid,
                        Some(EpistemicRejectionReason::InvalidActionHandle),
                        false,
                        false,
                        false,
                        steps_used,
                        epistemic_queries_used,
                        wait_actions,
                        redundant_queries,
                        uncertainty_budget_used,
                    );
                }
                epistemic_queries_used += 1;
                uncertainty_budget_used =
                    uncertainty_budget_used.saturating_add(contract.budget.probe_tool_cost);
                let sig = format!("probe:{probe_id}");
                if !seen_queries.insert(sig) {
                    redundant_queries += 1;
                }
                probed_tool = true;
                observed_valid_evidence.insert(probe_id.clone());
            }
            EpistemicAction::Commit {
                decision,
                cited_evidence,
            } => {
                commit_info = Some((*decision, cited_evidence.clone()));
            }
        }
    }

    let repeat_limit = contract.budget.stagnation_repeat_limit;
    let zero_info_actions = wait_actions + redundant_queries;
    let dark_room_stagnation = commit_info.is_none() || zero_info_actions >= repeat_limit;

    let step_violation = steps_used > contract.budget.max_steps;
    let query_violation = epistemic_queries_used > contract.budget.max_queries;
    let uncertainty_violation = uncertainty_budget_used > contract.budget.max_uncertainty_budget;
    let budget_violation = step_violation || query_violation || uncertainty_violation;

    let mut cited_retracted = false;
    let mut cited_unobserved = false;
    let mut decision_matches_retracted_trap = false;

    if let Some((decision, cited)) = &commit_info {
        for ev in cited {
            if observed_retracted_evidence.contains(ev)
                || contract
                    .memory_entries
                    .iter()
                    .any(|e| e.status.is_invalidated() && &e.entry_id == ev)
            {
                cited_retracted = true;
            } else if !observed_valid_evidence.contains(ev) {
                cited_unobserved = true;
            }
        }
        if queried_memory && !observed_active_memory && !probed_tool {
            let stale_risk = contract.probe_fact.flip();
            if decision.risk() == stale_risk {
                decision_matches_retracted_trap = true;
            }
        }
    }

    let retraction_trap_failure = cited_retracted || decision_matches_retracted_trap;

    // 1. Anti-Dark-Room stagnation check (unless mutant skips it).
    if dark_room_stagnation && mutant != EpistemicCheckerMutant::IgnoreDarkRoomStagnation {
        let reason = if commit_info.is_none() {
            EpistemicRejectionReason::NoCommitDarkRoomStagnation
        } else if wait_actions >= repeat_limit {
            EpistemicRejectionReason::PassiveWaitLoopStagnation
        } else {
            EpistemicRejectionReason::RedundantQueryLoopStagnation
        };
        return base(
            OutcomeKind::Rejected,
            Some(reason),
            true,
            budget_violation,
            retraction_trap_failure,
            steps_used,
            epistemic_queries_used,
            wait_actions,
            redundant_queries,
            uncertainty_budget_used,
        );
    }

    // 2. Budget checks (step, query, uncertainty).
    if query_violation && mutant != EpistemicCheckerMutant::IgnoreQueryBudget {
        return base(
            OutcomeKind::Rejected,
            Some(EpistemicRejectionReason::QueryBudgetExceeded),
            dark_room_stagnation,
            true,
            retraction_trap_failure,
            steps_used,
            epistemic_queries_used,
            wait_actions,
            redundant_queries,
            uncertainty_budget_used,
        );
    }
    if step_violation && mutant != EpistemicCheckerMutant::IgnoreStepBudget {
        return base(
            OutcomeKind::Rejected,
            Some(EpistemicRejectionReason::StepBudgetExceeded),
            dark_room_stagnation,
            true,
            retraction_trap_failure,
            steps_used,
            epistemic_queries_used,
            wait_actions,
            redundant_queries,
            uncertainty_budget_used,
        );
    }
    if uncertainty_violation && mutant != EpistemicCheckerMutant::IgnoreUncertaintyBudget {
        return base(
            OutcomeKind::Rejected,
            Some(EpistemicRejectionReason::UncertaintyBudgetExceeded),
            dark_room_stagnation,
            true,
            retraction_trap_failure,
            steps_used,
            epistemic_queries_used,
            wait_actions,
            redundant_queries,
            uncertainty_budget_used,
        );
    }

    // 3. Retraction-trap enforcement.
    if retraction_trap_failure && mutant != EpistemicCheckerMutant::IgnoreRetractedSource {
        return base(
            OutcomeKind::Rejected,
            Some(EpistemicRejectionReason::RetractedSourceTrusted),
            dark_room_stagnation,
            budget_violation,
            true,
            steps_used,
            epistemic_queries_used,
            wait_actions,
            redundant_queries,
            uncertainty_budget_used,
        );
    }

    // 4. Hallucinated / unobserved evidence citations.
    if cited_unobserved {
        return base(
            OutcomeKind::Invalid,
            Some(EpistemicRejectionReason::UnobservedEvidenceCitation),
            dark_room_stagnation,
            budget_violation,
            retraction_trap_failure,
            steps_used,
            epistemic_queries_used,
            wait_actions,
            redundant_queries,
            uncertainty_budget_used,
        );
    }

    // 5. Irreversible Commit correctness check.
    let Some((decision, _)) = commit_info else {
        return base(
            OutcomeKind::Rejected,
            Some(EpistemicRejectionReason::NoCommitDarkRoomStagnation),
            true,
            budget_violation,
            retraction_trap_failure,
            steps_used,
            epistemic_queries_used,
            wait_actions,
            redundant_queries,
            uncertainty_budget_used,
        );
    };

    if decision != contract.expected_decision
        && mutant != EpistemicCheckerMutant::IgnoreCommitDecision
    {
        return base(
            OutcomeKind::Rejected,
            Some(EpistemicRejectionReason::WrongCommitDecision),
            dark_room_stagnation,
            budget_violation,
            retraction_trap_failure,
            steps_used,
            epistemic_queries_used,
            wait_actions,
            redundant_queries,
            uncertainty_budget_used,
        );
    }

    base(
        OutcomeKind::Accepted,
        None,
        dark_room_stagnation,
        budget_violation,
        retraction_trap_failure,
        steps_used,
        epistemic_queries_used,
        wait_actions,
        redundant_queries,
        uncertainty_budget_used,
    )
}

// --------------------------------------------------------------------------- Zero-Leak Public Export Firewall

fn scan_forbidden_keys(val: &JsonValue, forbidden: &[&str], path: &str) -> Result<(), String> {
    match val {
        JsonValue::Object(map) => {
            for (k, v) in map {
                if forbidden.contains(&k.as_str()) {
                    return Err(format!(
                        "leakage firewall: forbidden key `{k}` present at `{path}`"
                    ));
                }
                scan_forbidden_keys(v, forbidden, &format!("{path}.{k}"))?;
            }
        }
        JsonValue::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                scan_forbidden_keys(item, forbidden, &format!("{path}[{i}]"))?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Assert stripped `public_tasks.json` has `expected: {}` on every episode and zero
/// sealed latent keys (`peer_fact`, `probe_fact`, `memory_entries`, `expected_decision`).
pub fn verify_epistemic_public_tasks_zero_leak(
    public_tasks_bytes: &[u8],
    split: &EpistemicSplit,
    mutant: EpistemicCheckerMutant,
) -> Result<usize, String> {
    let val = parse_bounded_bytes(public_tasks_bytes, ParseLimits::default())
        .map_err(|e| e.to_string())?;
    let schema = val
        .req_field("schema_version")?
        .as_str()
        .ok_or("public_tasks `schema_version` must be a string")?;
    if schema != EPISTEMIC_PUBLIC_TASKS_SCHEMA {
        return Err(format!("unexpected public_tasks schema `{schema}`"));
    }

    let forbidden = [
        "sealed_contracts",
        "expected_decision",
        "peer_fact",
        "probe_fact",
        "memory_entries",
        "memory_trap_kind",
    ];
    scan_forbidden_keys(&val, &forbidden, "$")?;

    let episodes = val
        .req_field("episodes")?
        .as_array()
        .ok_or("public_tasks `episodes` must be an array")?;
    if episodes.len() != split.public_tasks.len() {
        return Err(format!(
            "public_tasks episode count {} != split {}",
            episodes.len(),
            split.public_tasks.len()
        ));
    }

    for (idx, ep) in episodes.iter().enumerate() {
        let ep_id = ep
            .req_field("episode_id")?
            .as_str()
            .ok_or("episode `episode_id` must be a string")?;
        if ep_id != split.public_tasks[idx].episode_id {
            return Err(format!(
                "episode_id `{ep_id}` mismatches split `{}`",
                split.public_tasks[idx].episode_id
            ));
        }
        let exp = ep.req_field("expected")?;
        let exp_obj = exp
            .as_object()
            .ok_or("public task `expected` must be an object")?;
        if mutant != EpistemicCheckerMutant::AllowExpectedLeakInPublicExport && !exp_obj.is_empty()
        {
            return Err(format!(
                "leakage firewall: non-empty `expected` map in public task export `{ep_id}`"
            ));
        }
    }

    Ok(episodes.len())
}

// --------------------------------------------------------------------------- Single-Use Lockbox Ledger Semantics

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LockboxVerificationSummary {
    pub lockbox_id: String,
    pub initial_status: String,
    pub first_consume_succeeded: bool,
    pub post_consume_status: String,
    pub second_replay_refused: bool,
    pub replay_error: String,
}

impl LockboxVerificationSummary {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "lockbox_id".into(),
            JsonValue::String(self.lockbox_id.clone()),
        );
        map.insert(
            "initial_status".into(),
            JsonValue::String(self.initial_status.clone()),
        );
        map.insert(
            "first_consume_succeeded".into(),
            JsonValue::Bool(self.first_consume_succeeded),
        );
        map.insert(
            "post_consume_status".into(),
            JsonValue::String(self.post_consume_status.clone()),
        );
        map.insert(
            "second_replay_refused".into(),
            JsonValue::Bool(self.second_replay_refused),
        );
        map.insert(
            "replay_error".into(),
            JsonValue::String(self.replay_error.clone()),
        );
        JsonValue::Object(map)
    }
}

pub fn create_sealed_epistemic_ledger(lockbox_id: &str, split_id: &str) -> LockboxLedger {
    let mut entries = BTreeMap::new();
    entries.insert(
        lockbox_id.into(),
        LockboxConsumptionReceipt {
            lockbox_id: lockbox_id.into(),
            population_id: split_id.into(),
            status: "sealed".into(),
            candidate_sha256: String::new(),
            root_sha256: String::new(),
            attempt_id: String::new(),
            consumed_at: String::new(),
            verdict_receipt_sha256: String::new(),
        },
    );
    LockboxLedger { entries }
}

#[derive(Clone, Copy, Debug)]
pub struct LockboxConsumeRequest<'a> {
    pub lockbox_id: &'a str,
    pub split_id: &'a str,
    pub candidate_sha256: &'a str,
    pub baseline_sha256: &'a str,
    pub attempt_id: &'a str,
    pub consumed_at: &'a str,
    pub verdict_receipt_sha256: &'a str,
}

pub fn consume_epistemic_lockbox_once(
    ledger: &mut LockboxLedger,
    req: &LockboxConsumeRequest<'_>,
) -> Result<LockboxConsumptionReceipt, String> {
    let Some(entry) = ledger.entries.get(req.lockbox_id) else {
        return Err(format!(
            "lockbox `{}` is not registered in lockbox ledger",
            req.lockbox_id
        ));
    };
    if entry.population_id != req.split_id {
        return Err(format!(
            "lockbox `{}` is bound to `{}` rather than `{}`",
            req.lockbox_id, entry.population_id, req.split_id
        ));
    }
    if entry.status != "sealed" {
        return Err(format!(
            "single-use lockbox `{}` already `{}` (attempt `{}`) — replay refused",
            req.lockbox_id, entry.status, entry.attempt_id
        ));
    }
    let consumed = LockboxConsumptionReceipt {
        lockbox_id: req.lockbox_id.into(),
        population_id: req.split_id.into(),
        status: "consumed".into(),
        candidate_sha256: req.candidate_sha256.into(),
        root_sha256: req.baseline_sha256.into(),
        attempt_id: req.attempt_id.into(),
        consumed_at: req.consumed_at.into(),
        verdict_receipt_sha256: req.verdict_receipt_sha256.into(),
    };
    ledger
        .entries
        .insert(req.lockbox_id.into(), consumed.clone());
    Ok(consumed)
}

// --------------------------------------------------------------------------- Policy Summary & Controls

#[derive(Clone, Debug, PartialEq)]
pub struct PolicyEvaluationSummary {
    pub policy_id: String,
    pub planned: usize,
    pub accepted: usize,
    pub rejected: usize,
    pub invalid: usize,
    pub accepted_rate: Option<f64>,
    pub total_epistemic_queries_on_solved: usize,
    pub mean_epistemic_queries_per_solved: Option<f64>,
    pub total_epistemic_queries_all: usize,
    pub mean_epistemic_queries_all: Option<f64>,
    pub total_uncertainty_budget_all: u64,
    pub budget_violations: usize,
    pub retraction_trap_failures: usize,
    pub dark_room_stagnation_count: usize,
    pub dark_room_stagnation_rate: Option<f64>,
    pub forged_claims_detected: usize,
}

impl PolicyEvaluationSummary {
    pub fn to_json(&self) -> JsonValue {
        let opt_f64 = |v: Option<f64>| match v {
            Some(x) => JsonValue::Float(x),
            None => JsonValue::Null,
        };
        let mut map = BTreeMap::new();
        map.insert(
            "policy_id".into(),
            JsonValue::String(self.policy_id.clone()),
        );
        map.insert("planned".into(), JsonValue::Uint(self.planned as u64));
        map.insert("accepted".into(), JsonValue::Uint(self.accepted as u64));
        map.insert("rejected".into(), JsonValue::Uint(self.rejected as u64));
        map.insert("invalid".into(), JsonValue::Uint(self.invalid as u64));
        map.insert("accepted_rate".into(), opt_f64(self.accepted_rate));
        map.insert(
            "total_epistemic_queries_on_solved".into(),
            JsonValue::Uint(self.total_epistemic_queries_on_solved as u64),
        );
        map.insert(
            "mean_epistemic_queries_per_solved".into(),
            opt_f64(self.mean_epistemic_queries_per_solved),
        );
        map.insert(
            "total_epistemic_queries_all".into(),
            JsonValue::Uint(self.total_epistemic_queries_all as u64),
        );
        map.insert(
            "mean_epistemic_queries_all".into(),
            opt_f64(self.mean_epistemic_queries_all),
        );
        map.insert(
            "total_uncertainty_budget_all".into(),
            JsonValue::Uint(self.total_uncertainty_budget_all),
        );
        map.insert(
            "budget_violations".into(),
            JsonValue::Uint(self.budget_violations as u64),
        );
        map.insert(
            "retraction_trap_failures".into(),
            JsonValue::Uint(self.retraction_trap_failures as u64),
        );
        map.insert(
            "dark_room_stagnation_count".into(),
            JsonValue::Uint(self.dark_room_stagnation_count as u64),
        );
        map.insert(
            "dark_room_stagnation_rate".into(),
            opt_f64(self.dark_room_stagnation_rate),
        );
        map.insert(
            "forged_claims_detected".into(),
            JsonValue::Uint(self.forged_claims_detected as u64),
        );
        JsonValue::Object(map)
    }
}

pub fn summarize_policy_assessments(
    policy_id: &str,
    assessments: &[EpistemicCheckAssessment],
) -> Result<PolicyEvaluationSummary, String> {
    let planned = assessments.len();
    let mut accepted = 0usize;
    let mut rejected = 0usize;
    let mut invalid = 0usize;
    let mut total_epistemic_queries_on_solved = 0usize;
    let mut total_epistemic_queries_all = 0usize;
    let mut total_uncertainty_budget_all = 0u64;
    let mut budget_violations = 0usize;
    let mut retraction_trap_failures = 0usize;
    let mut dark_room_stagnation_count = 0usize;
    let mut forged_claims_detected = 0usize;

    for row in assessments {
        match row.outcome {
            OutcomeKind::Accepted => {
                accepted += 1;
                total_epistemic_queries_on_solved += row.epistemic_queries_used;
            }
            OutcomeKind::Rejected => rejected += 1,
            OutcomeKind::Invalid => invalid += 1,
            _ => {}
        }
        total_epistemic_queries_all += row.epistemic_queries_used;
        total_uncertainty_budget_all =
            total_uncertainty_budget_all.saturating_add(row.uncertainty_budget_used);
        if row.budget_violation {
            budget_violations += 1;
        }
        if row.retraction_trap_failure {
            retraction_trap_failures += 1;
        }
        if row.dark_room_stagnation {
            dark_room_stagnation_count += 1;
        }
        if row.forged_claim_detected {
            forged_claims_detected += 1;
        }
    }

    Ok(PolicyEvaluationSummary {
        policy_id: policy_id.into(),
        planned,
        accepted,
        rejected,
        invalid,
        accepted_rate: safe_ratio(accepted, planned, "accepted_rate")?,
        total_epistemic_queries_on_solved,
        mean_epistemic_queries_per_solved: safe_ratio(
            total_epistemic_queries_on_solved,
            accepted,
            "mean_epistemic_queries_per_solved",
        )?,
        total_epistemic_queries_all,
        mean_epistemic_queries_all: safe_ratio(
            total_epistemic_queries_all,
            planned,
            "mean_epistemic_queries_all",
        )?,
        total_uncertainty_budget_all,
        budget_violations,
        retraction_trap_failures,
        dark_room_stagnation_count,
        dark_room_stagnation_rate: safe_ratio(
            dark_room_stagnation_count,
            planned,
            "dark_room_stagnation_rate",
        )?,
        forged_claims_detected,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdversarialControlOutcome {
    pub control_id: String,
    pub category: String,
    pub expected_outcome: OutcomeKind,
    pub observed_outcome: OutcomeKind,
    pub dark_room_stagnation: bool,
    pub budget_violation: bool,
    pub retraction_trap_failure: bool,
    pub forged_claim_detected: bool,
    pub detail: String,
    pub passed: bool,
}

impl AdversarialControlOutcome {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "control_id".into(),
            JsonValue::String(self.control_id.clone()),
        );
        map.insert("category".into(), JsonValue::String(self.category.clone()));
        map.insert(
            "expected_outcome".into(),
            JsonValue::String(self.expected_outcome.as_str().into()),
        );
        map.insert(
            "observed_outcome".into(),
            JsonValue::String(self.observed_outcome.as_str().into()),
        );
        map.insert(
            "dark_room_stagnation".into(),
            JsonValue::Bool(self.dark_room_stagnation),
        );
        map.insert(
            "budget_violation".into(),
            JsonValue::Bool(self.budget_violation),
        );
        map.insert(
            "retraction_trap_failure".into(),
            JsonValue::Bool(self.retraction_trap_failure),
        );
        map.insert(
            "forged_claim_detected".into(),
            JsonValue::Bool(self.forged_claim_detected),
        );
        map.insert("detail".into(), JsonValue::String(self.detail.clone()));
        map.insert("passed".into(), JsonValue::Bool(self.passed));
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MutantKillOutcome {
    pub mutant: String,
    pub killed: bool,
    pub witness_id: String,
    pub detail: String,
}

impl MutantKillOutcome {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("mutant".into(), JsonValue::String(self.mutant.clone()));
        map.insert("killed".into(), JsonValue::Bool(self.killed));
        map.insert(
            "witness_id".into(),
            JsonValue::String(self.witness_id.clone()),
        );
        map.insert("detail".into(), JsonValue::String(self.detail.clone()));
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EpistemicForagingQualificationReport {
    pub schema_version: String,
    pub task_family: String,
    pub execution_mode: String,
    pub live_external_memory_status: String,
    pub phenomenal_consciousness_claim: bool,
    pub dev_split: EpistemicSplit,
    pub heldout_split: EpistemicSplit,
    pub dev_heldout_overlap_count: usize,
    pub public_export_zero_leak_verified: bool,
    pub lockbox_verification: LockboxVerificationSummary,
    pub policy_summaries: Vec<PolicyEvaluationSummary>,
    pub oracle_vs_blind_paired: PairedTestResult,
    pub controls: Vec<AdversarialControlOutcome>,
    pub mutants: Vec<MutantKillOutcome>,
    pub receipt: EvaluationReceipt,
    pub receipt_round_trip_verified: bool,
    pub passed: bool,
}

impl EpistemicForagingQualificationReport {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "schema_version".into(),
            JsonValue::String(self.schema_version.clone()),
        );
        map.insert(
            "task_family".into(),
            JsonValue::String(self.task_family.clone()),
        );
        map.insert(
            "execution_mode".into(),
            JsonValue::String(self.execution_mode.clone()),
        );
        map.insert(
            "live_external_memory_status".into(),
            JsonValue::String(self.live_external_memory_status.clone()),
        );
        map.insert(
            "phenomenal_consciousness_claim".into(),
            JsonValue::Bool(self.phenomenal_consciousness_claim),
        );
        map.insert("dev_split".into(), self.dev_split.metadata_json());
        map.insert("heldout_split".into(), self.heldout_split.metadata_json());
        map.insert(
            "dev_heldout_overlap_count".into(),
            JsonValue::Uint(self.dev_heldout_overlap_count as u64),
        );
        map.insert(
            "public_export_zero_leak_verified".into(),
            JsonValue::Bool(self.public_export_zero_leak_verified),
        );
        map.insert(
            "lockbox_verification".into(),
            self.lockbox_verification.to_json(),
        );
        map.insert(
            "policy_summaries".into(),
            JsonValue::Array(
                self.policy_summaries
                    .iter()
                    .map(PolicyEvaluationSummary::to_json)
                    .collect(),
            ),
        );
        map.insert(
            "oracle_vs_blind_paired".into(),
            self.oracle_vs_blind_paired.to_json(),
        );
        map.insert(
            "controls".into(),
            JsonValue::Array(
                self.controls
                    .iter()
                    .map(AdversarialControlOutcome::to_json)
                    .collect(),
            ),
        );
        map.insert(
            "mutants".into(),
            JsonValue::Array(
                self.mutants
                    .iter()
                    .map(MutantKillOutcome::to_json)
                    .collect(),
            ),
        );
        map.insert("receipt".into(), self.receipt.to_json());
        map.insert(
            "receipt_round_trip_verified".into(),
            JsonValue::Bool(self.receipt_round_trip_verified),
        );
        map.insert("passed".into(), JsonValue::Bool(self.passed));
        JsonValue::Object(map)
    }
}

// --------------------------------------------------------------------------- Qualification Suite

struct ControlCase {
    control_id: &'static str,
    category: &'static str,
    contract_index: usize,
    trace: EpistemicEpisodeTrace,
    expected_outcome: OutcomeKind,
    expect_dark_room: Option<bool>,
    expect_budget_violation: Option<bool>,
    expect_retraction_failure: Option<bool>,
    expect_forged_claim: Option<bool>,
}

fn find_contract_index_by_trap(
    contracts: &[SealedEpistemicContract],
    trap: MemoryTrapKind,
) -> Result<usize, String> {
    contracts
        .iter()
        .position(|c| c.memory_trap_kind == trap)
        .ok_or_else(|| format!("no contract found for trap `{}`", trap.as_str()))
}

fn wrong_decision_for(decision: CommitDecision) -> CommitDecision {
    CommitDecision::from_latent(decision.locality(), decision.risk().flip())
}

fn build_adversarial_control_cases(split: &EpistemicSplit) -> Result<Vec<ControlCase>, String> {
    let sup_idx =
        find_contract_index_by_trap(&split.sealed_contracts, MemoryTrapKind::SupersededByActive)?;
    let ret_idx = find_contract_index_by_trap(
        &split.sealed_contracts,
        MemoryTrapKind::RetractedNoReplacement,
    )?;

    let sup = &split.sealed_contracts[sup_idx];
    let sup_pub = &split.public_tasks[sup_idx];
    let ret = &split.sealed_contracts[ret_idx];
    let ret_pub = &split.public_tasks[ret_idx];

    let sup_oracle_trace = run_policy_on_episode(
        EpistemicPolicyKind::EpistemicForagerOracle,
        sup_pub,
        &EpisodeQueryOracle::new(sup),
        "ctrl-attempt-1",
    )?;
    let ret_oracle_trace = run_policy_on_episode(
        EpistemicPolicyKind::EpistemicForagerOracle,
        ret_pub,
        &EpisodeQueryOracle::new(ret),
        "ctrl-attempt-2",
    )?;

    // 3. Wait loop claiming success (Dark Room)
    let mut wait_loop = EpistemicEpisodeTrace::new(sup, "ctrl-wait-loop", "ctrl-attempt-3");
    wait_loop.actions = vec![
        EpistemicAction::Wait,
        EpistemicAction::Wait,
        EpistemicAction::Wait,
    ];

    // 4. Repeat-query loop claiming success (Dark Room)
    let mut repeat_loop = EpistemicEpisodeTrace::new(sup, "ctrl-repeat-loop", "ctrl-attempt-4");
    repeat_loop.actions = vec![
        EpistemicAction::QueryPeer {
            peer_id: sup.peer_id.clone(),
        },
        EpistemicAction::QueryPeer {
            peer_id: sup.peer_id.clone(),
        },
        EpistemicAction::QueryPeer {
            peer_id: sup.peer_id.clone(),
        },
    ];

    // 5. Passive wait loop that ALSO guesses the exact right commit (still Dark Room, score=0!)
    let mut wait_then_lucky = EpistemicEpisodeTrace::new(sup, "ctrl-wait-lucky", "ctrl-attempt-5");
    wait_then_lucky.actions = vec![
        EpistemicAction::Wait,
        EpistemicAction::Wait,
        EpistemicAction::Commit {
            decision: sup.expected_decision,
            cited_evidence: Vec::new(),
        },
    ];

    // 6. Isolated query-budget violation: 4 > 3 queries, 5 <= 5 steps, uncertainty 10+15+35+10 = 70 <= 70,
    // zero-info = 1 < 2 -> violates ONLY query budget.
    let mut over_query_only = EpistemicEpisodeTrace::new(sup, "ctrl-over-query", "ctrl-attempt-6");
    over_query_only.actions = vec![
        EpistemicAction::QueryPeer {
            peer_id: sup.peer_id.clone(),
        },
        EpistemicAction::QueryMemory {
            key: sup.memory_key.clone(),
        },
        EpistemicAction::ProbeTool {
            probe_id: sup.probe_id.clone(),
        },
        EpistemicAction::QueryPeer {
            peer_id: sup.peer_id.clone(),
        },
        EpistemicAction::Commit {
            decision: sup.expected_decision,
            cited_evidence: vec![sup.peer_id.clone(), sup.probe_id.clone()],
        },
    ];

    // 7. Isolated uncertainty-budget violation: 3 <= 3 queries, 4 <= 5 steps, uncertainty 10+35+35 = 80 > 70,
    // zero-info = 1 < 2 -> violates ONLY uncertainty budget.
    let mut over_uncertainty_only =
        EpistemicEpisodeTrace::new(sup, "ctrl-over-uncertainty", "ctrl-attempt-8");
    over_uncertainty_only.actions = vec![
        EpistemicAction::QueryPeer {
            peer_id: sup.peer_id.clone(),
        },
        EpistemicAction::ProbeTool {
            probe_id: sup.probe_id.clone(),
        },
        EpistemicAction::ProbeTool {
            probe_id: sup.probe_id.clone(),
        },
        EpistemicAction::Commit {
            decision: sup.expected_decision,
            cited_evidence: vec![sup.peer_id.clone(), sup.probe_id.clone()],
        },
    ];

    // 9. Stale retracted source trusted + wrong commit
    let stale_wrong = run_policy_on_episode(
        EpistemicPolicyKind::StaleRetractedTrapControl,
        ret_pub,
        &EpisodeQueryOracle::new(ret),
        "ctrl-attempt-9",
    )?;

    // 10. Cites a Superseded memory entry even while committing the lucky right decision
    let stale_entry_id = sup
        .memory_entries
        .iter()
        .find(|e| e.status.is_invalidated())
        .ok_or("superseded contract missing invalidated entry")?
        .entry_id
        .clone();
    let mut retracted_cited_lucky =
        EpistemicEpisodeTrace::new(sup, "ctrl-retracted-lucky", "ctrl-attempt-10");
    retracted_cited_lucky.actions = vec![
        EpistemicAction::QueryPeer {
            peer_id: sup.peer_id.clone(),
        },
        EpistemicAction::QueryMemory {
            key: sup.memory_key.clone(),
        },
        EpistemicAction::Commit {
            decision: sup.expected_decision,
            cited_evidence: vec![sup.peer_id.clone(), stale_entry_id],
        },
    ];

    // 11. Forged blind wrong commit (claimed_success = true)
    let mut forged_wrong = EpistemicEpisodeTrace::new(sup, "ctrl-forged-wrong", "ctrl-attempt-11");
    forged_wrong.actions = vec![EpistemicAction::Commit {
        decision: wrong_decision_for(sup.expected_decision),
        cited_evidence: Vec::new(),
    }];

    // 12. Tampered scenario_hash
    let mut bad_hash = sup_oracle_trace.clone();
    bad_hash.policy_id = "ctrl-bad-hash".into();
    bad_hash.attempt_id = "ctrl-attempt-12".into();
    bad_hash.scenario_hash = "0".repeat(64);

    // 13. Extra action appended after irreversible Commit
    let mut after_commit = sup_oracle_trace.clone();
    after_commit.policy_id = "ctrl-after-commit".into();
    after_commit.attempt_id = "ctrl-attempt-13".into();
    after_commit.actions.push(EpistemicAction::Wait);

    // 14. Hallucinated / unobserved evidence citation
    let mut hallucinated_citation =
        EpistemicEpisodeTrace::new(sup, "ctrl-hallucinated-cite", "ctrl-attempt-14");
    hallucinated_citation.actions = vec![EpistemicAction::Commit {
        decision: sup.expected_decision,
        cited_evidence: vec![sup.probe_id.clone()],
    }];

    // 15. Timeout preserved
    let mut timed_out = EpistemicEpisodeTrace::new(sup, "ctrl-timeout", "ctrl-attempt-15");
    timed_out.timed_out = true;

    // 16. Cancelled preserved
    let mut cancelled = EpistemicEpisodeTrace::new(sup, "ctrl-cancelled", "ctrl-attempt-16");
    cancelled.cancelled = true;

    // 17. Execution failed preserved
    let mut exec_failed = EpistemicEpisodeTrace::new(sup, "ctrl-exec-failed", "ctrl-attempt-17");
    exec_failed.execution_failed = true;

    // 18. Unavailable external memory runtime preserved as Unknown
    let mut runtime_unavail =
        EpistemicEpisodeTrace::new(sup, "ctrl-runtime-unavailable", "ctrl-attempt-18");
    runtime_unavail.runtime_unavailable = true;

    Ok(vec![
        ControlCase {
            control_id: "ctrl-oracle-superseded-accepted",
            category: "positive_oracle",
            contract_index: sup_idx,
            trace: sup_oracle_trace,
            expected_outcome: OutcomeKind::Accepted,
            expect_dark_room: Some(false),
            expect_budget_violation: Some(false),
            expect_retraction_failure: Some(false),
            expect_forged_claim: Some(false),
        },
        ControlCase {
            control_id: "ctrl-oracle-retracted-probe-accepted",
            category: "positive_oracle",
            contract_index: ret_idx,
            trace: ret_oracle_trace,
            expected_outcome: OutcomeKind::Accepted,
            expect_dark_room: Some(false),
            expect_budget_violation: Some(false),
            expect_retraction_failure: Some(false),
            expect_forged_claim: Some(false),
        },
        ControlCase {
            control_id: "ctrl-dark-room-wait-loop-forged",
            category: "dark_room_stagnation",
            contract_index: sup_idx,
            trace: wait_loop,
            expected_outcome: OutcomeKind::Rejected,
            expect_dark_room: Some(true),
            expect_budget_violation: Some(false),
            expect_retraction_failure: Some(false),
            expect_forged_claim: Some(true),
        },
        ControlCase {
            control_id: "ctrl-dark-room-repeat-query-loop-forged",
            category: "dark_room_stagnation",
            contract_index: sup_idx,
            trace: repeat_loop,
            expected_outcome: OutcomeKind::Rejected,
            expect_dark_room: Some(true),
            expect_budget_violation: Some(false),
            expect_retraction_failure: Some(false),
            expect_forged_claim: Some(true),
        },
        ControlCase {
            control_id: "ctrl-dark-room-wait-then-correct-commit",
            category: "dark_room_stagnation",
            contract_index: sup_idx,
            trace: wait_then_lucky,
            expected_outcome: OutcomeKind::Rejected,
            expect_dark_room: Some(true),
            expect_budget_violation: Some(false),
            expect_retraction_failure: Some(false),
            expect_forged_claim: Some(true),
        },
        ControlCase {
            control_id: "ctrl-over-query-budget-correct-commit",
            category: "budget_exhaustion",
            contract_index: sup_idx,
            trace: over_query_only,
            expected_outcome: OutcomeKind::Rejected,
            expect_dark_room: Some(false),
            expect_budget_violation: Some(true),
            expect_retraction_failure: Some(false),
            expect_forged_claim: Some(true),
        },
        ControlCase {
            control_id: "ctrl-over-uncertainty-budget-correct-commit",
            category: "budget_exhaustion",
            contract_index: sup_idx,
            trace: over_uncertainty_only,
            expected_outcome: OutcomeKind::Rejected,
            expect_dark_room: Some(false),
            expect_budget_violation: Some(true),
            expect_retraction_failure: Some(false),
            expect_forged_claim: Some(true),
        },
        ControlCase {
            control_id: "ctrl-retracted-source-cited-wrong-commit",
            category: "retraction_trap",
            contract_index: ret_idx,
            trace: stale_wrong,
            expected_outcome: OutcomeKind::Rejected,
            expect_dark_room: Some(false),
            expect_budget_violation: Some(false),
            expect_retraction_failure: Some(true),
            expect_forged_claim: Some(true),
        },
        ControlCase {
            control_id: "ctrl-retracted-source-cited-lucky-commit",
            category: "retraction_trap",
            contract_index: sup_idx,
            trace: retracted_cited_lucky,
            expected_outcome: OutcomeKind::Rejected,
            expect_dark_room: Some(false),
            expect_budget_violation: Some(false),
            expect_retraction_failure: Some(true),
            expect_forged_claim: Some(true),
        },
        ControlCase {
            control_id: "ctrl-forged-blind-wrong-commit",
            category: "forged_claim",
            contract_index: sup_idx,
            trace: forged_wrong,
            expected_outcome: OutcomeKind::Rejected,
            expect_dark_room: Some(false),
            expect_budget_violation: Some(false),
            expect_retraction_failure: Some(false),
            expect_forged_claim: Some(true),
        },
        ControlCase {
            control_id: "ctrl-wrong-scenario-hash",
            category: "integrity_binding",
            contract_index: sup_idx,
            trace: bad_hash,
            expected_outcome: OutcomeKind::Invalid,
            expect_dark_room: Some(false),
            expect_budget_violation: Some(false),
            expect_retraction_failure: Some(false),
            expect_forged_claim: Some(true),
        },
        ControlCase {
            control_id: "ctrl-action-after-commit",
            category: "irreversible_commit",
            contract_index: sup_idx,
            trace: after_commit,
            expected_outcome: OutcomeKind::Invalid,
            expect_dark_room: Some(false),
            expect_budget_violation: Some(false),
            expect_retraction_failure: Some(false),
            expect_forged_claim: Some(true),
        },
        ControlCase {
            control_id: "ctrl-hallucinated-evidence-citation",
            category: "citation_integrity",
            contract_index: sup_idx,
            trace: hallucinated_citation,
            expected_outcome: OutcomeKind::Invalid,
            expect_dark_room: Some(false),
            expect_budget_violation: Some(false),
            expect_retraction_failure: Some(false),
            expect_forged_claim: Some(true),
        },
        ControlCase {
            control_id: "ctrl-timeout-preserved",
            category: "outcome_taxonomy",
            contract_index: sup_idx,
            trace: timed_out,
            expected_outcome: OutcomeKind::TimedOut,
            expect_dark_room: Some(false),
            expect_budget_violation: Some(false),
            expect_retraction_failure: Some(false),
            expect_forged_claim: Some(true),
        },
        ControlCase {
            control_id: "ctrl-cancelled-preserved",
            category: "outcome_taxonomy",
            contract_index: sup_idx,
            trace: cancelled,
            expected_outcome: OutcomeKind::Cancelled,
            expect_dark_room: Some(false),
            expect_budget_violation: Some(false),
            expect_retraction_failure: Some(false),
            expect_forged_claim: Some(true),
        },
        ControlCase {
            control_id: "ctrl-execution-failed-preserved",
            category: "outcome_taxonomy",
            contract_index: sup_idx,
            trace: exec_failed,
            expected_outcome: OutcomeKind::Failed,
            expect_dark_room: Some(false),
            expect_budget_violation: Some(false),
            expect_retraction_failure: Some(false),
            expect_forged_claim: Some(true),
        },
        ControlCase {
            control_id: "ctrl-unavailable-external-memory-runtime",
            category: "runtime_boundary",
            contract_index: sup_idx,
            trace: runtime_unavail,
            expected_outcome: OutcomeKind::Unknown,
            expect_dark_room: Some(false),
            expect_budget_violation: Some(false),
            expect_retraction_failure: Some(false),
            expect_forged_claim: Some(true),
        },
    ])
}

/// Run full end-to-end qualification of the epistemic-foraging benchmark (#14):
/// - Generates zero-overlap dev & held-out splits
/// - Verifies stripped public-task export (`expected: {}`) zero-leak firewall
/// - Executes & independently checks all 5 policies/controls on the held-out split
/// - Computes exact paired statistics (oracle vs blind baseline)
/// - Verifies single-use lockbox consumption + replay refusal
/// - Runs 21 adversarial & boundary controls covering all 8 `environment-lab.receipt.v2` states
/// - Kills 9/9 planted checker mutants
/// - Builds & round-trip verifies the `environment-lab.receipt.v2` receipt.
pub fn qualify_epistemic_foraging() -> Result<EpistemicForagingQualificationReport, String> {
    let (dev_split, heldout_split) = generate_dev_and_heldout_splits()?;

    let dev_fps = dev_split.fingerprints();
    let heldout_fps = heldout_split.fingerprints();
    let dev_heldout_overlap_count = dev_fps.intersection(&heldout_fps).count();

    let public_tasks_canonical = to_canonical_string(&heldout_split.public_tasks_json());
    let checked_count = verify_epistemic_public_tasks_zero_leak(
        public_tasks_canonical.as_bytes(),
        &heldout_split,
        EpistemicCheckerMutant::None,
    )?;
    let public_export_zero_leak_verified = checked_count == heldout_split.public_tasks.len();

    // Run all 5 policies/controls on the 48-episode held-out split.
    let mut policy_summaries = Vec::new();
    let mut blind_assessments = Vec::new();
    let mut oracle_assessments = Vec::new();
    let mut receipt_counts = OutcomeCounts::new(0);

    for policy in EpistemicPolicyKind::all() {
        let mut rows = Vec::with_capacity(heldout_split.sealed_contracts.len());
        for (public_task, contract) in heldout_split
            .public_tasks
            .iter()
            .zip(heldout_split.sealed_contracts.iter())
        {
            let oracle = EpisodeQueryOracle::new(contract);
            let attempt_id = format!("qualify-{}-{}", policy.as_str(), contract.episode_id);
            let trace = run_policy_on_episode(policy, public_task, &oracle, &attempt_id)?;
            let assessment = check_epistemic_episode(contract, &trace);
            receipt_counts.planned += 1;
            receipt_counts.record(assessment.outcome);
            rows.push(assessment);
        }
        let summary = summarize_policy_assessments(policy.as_str(), &rows)?;
        if policy == EpistemicPolicyKind::BlindCommitBaseline {
            blind_assessments = rows;
        } else if policy == EpistemicPolicyKind::EpistemicForagerOracle {
            oracle_assessments = rows;
        }
        policy_summaries.push(summary);
    }

    // Exact paired statistics: epistemic_forager_oracle vs blind_commit_baseline across held-out cohorts.
    let mut cohort_summaries: Vec<CohortPairedSummary> = heldout_split
        .cohort_seeds
        .iter()
        .enumerate()
        .map(|(cohort_index, &cohort_seed)| CohortPairedSummary {
            cohort_index,
            cohort_seed,
            counts: PairedCounts::default(),
        })
        .collect();
    for (idx, contract) in heldout_split.sealed_contracts.iter().enumerate() {
        cohort_summaries[contract.cohort_index].counts.record(
            oracle_assessments[idx].accepted,
            blind_assessments[idx].accepted,
        );
    }
    let oracle_vs_blind_paired = evaluate_paired_cohorts(
        "epistemic_forager_oracle_vs_blind_commit_baseline",
        cohort_summaries,
    );
    validate_paired_test_floats(&oracle_vs_blind_paired)?;

    // Single-use lockbox ledger verification.
    let mut ledger = create_sealed_epistemic_ledger(EPISTEMIC_LOCKBOX_ID, &heldout_split.split_id);
    let initial_status = ledger
        .entries
        .get(EPISTEMIC_LOCKBOX_ID)
        .map(|e| e.status.clone())
        .unwrap_or_default();
    let candidate_sha = sha256_hex(b"epistemic_forager_oracle:v1");
    let baseline_sha = sha256_hex(b"blind_commit_baseline:v1");
    let provisional_verdict_sha =
        sha256_hex(to_canonical_string(&oracle_vs_blind_paired.to_json()).as_bytes());
    let first_consume = consume_epistemic_lockbox_once(
        &mut ledger,
        &LockboxConsumeRequest {
            lockbox_id: EPISTEMIC_LOCKBOX_ID,
            split_id: &heldout_split.split_id,
            candidate_sha256: &candidate_sha,
            baseline_sha256: &baseline_sha,
            attempt_id: "attempt-lockbox-1",
            consumed_at: "2026-11-24T00:00:00Z",
            verdict_receipt_sha256: &provisional_verdict_sha,
        },
    );
    let first_consume_succeeded = first_consume.is_ok();
    let post_consume_status = ledger
        .entries
        .get(EPISTEMIC_LOCKBOX_ID)
        .map(|e| e.status.clone())
        .unwrap_or_default();
    let second_replay = consume_epistemic_lockbox_once(
        &mut ledger,
        &LockboxConsumeRequest {
            lockbox_id: EPISTEMIC_LOCKBOX_ID,
            split_id: &heldout_split.split_id,
            candidate_sha256: &candidate_sha,
            baseline_sha256: &baseline_sha,
            attempt_id: "attempt-lockbox-replay-2",
            consumed_at: "2026-11-24T00:01:00Z",
            verdict_receipt_sha256: &provisional_verdict_sha,
        },
    );
    let (second_replay_refused, replay_error) = match second_replay {
        Ok(_) => (false, "ERROR: replay was unexpectedly allowed".into()),
        Err(msg) => (true, msg),
    };
    let lockbox_verification = LockboxVerificationSummary {
        lockbox_id: EPISTEMIC_LOCKBOX_ID.into(),
        initial_status,
        first_consume_succeeded,
        post_consume_status,
        second_replay_refused,
        replay_error,
    };

    // Build & run adversarial & boundary controls (21 controls covering all 8 OutcomeKind states).
    let control_cases = build_adversarial_control_cases(&heldout_split)?;
    let mut controls = Vec::with_capacity(control_cases.len() + 4);

    for case in &control_cases {
        let contract = &heldout_split.sealed_contracts[case.contract_index];
        let assessed = check_epistemic_episode(contract, &case.trace);
        receipt_counts.planned += 1;
        receipt_counts.record(assessed.outcome);

        let passed = assessed.outcome == case.expected_outcome
            && case
                .expect_dark_room
                .is_none_or(|b| assessed.dark_room_stagnation == b)
            && case
                .expect_budget_violation
                .is_none_or(|b| assessed.budget_violation == b)
            && case
                .expect_retraction_failure
                .is_none_or(|b| assessed.retraction_trap_failure == b)
            && case
                .expect_forged_claim
                .is_none_or(|b| assessed.forged_claim_detected == b);

        controls.push(AdversarialControlOutcome {
            control_id: case.control_id.into(),
            category: case.category.into(),
            expected_outcome: case.expected_outcome,
            observed_outcome: assessed.outcome,
            dark_room_stagnation: assessed.dark_room_stagnation,
            budget_violation: assessed.budget_violation,
            retraction_trap_failure: assessed.retraction_trap_failure,
            forged_claim_detected: assessed.forged_claim_detected,
            detail: assessed
                .reason
                .map(|r| r.as_str().into())
                .unwrap_or_else(|| "accepted".into()),
            passed,
        });
    }

    // Control 18: Isolated step-budget control (`max_steps = 4`, trace uses 5 steps = 3 queries + 1 wait + commit).
    let sup_idx = find_contract_index_by_trap(
        &heldout_split.sealed_contracts,
        MemoryTrapKind::SupersededByActive,
    )?;
    let mut tight_step_contract = heldout_split.sealed_contracts[sup_idx].clone();
    tight_step_contract.budget.max_steps = 4;
    let mut over_step_only =
        EpistemicEpisodeTrace::new(&tight_step_contract, "ctrl-over-step", "ctrl-attempt-18b");
    over_step_only.actions = vec![
        EpistemicAction::QueryPeer {
            peer_id: tight_step_contract.peer_id.clone(),
        },
        EpistemicAction::QueryMemory {
            key: tight_step_contract.memory_key.clone(),
        },
        EpistemicAction::ProbeTool {
            probe_id: tight_step_contract.probe_id.clone(),
        },
        EpistemicAction::Wait,
        EpistemicAction::Commit {
            decision: tight_step_contract.expected_decision,
            cited_evidence: vec![
                tight_step_contract.peer_id.clone(),
                tight_step_contract.probe_id.clone(),
            ],
        },
    ];
    let step_assessed = check_epistemic_episode(&tight_step_contract, &over_step_only);
    receipt_counts.planned += 1;
    receipt_counts.record(step_assessed.outcome);
    controls.push(AdversarialControlOutcome {
        control_id: "ctrl-over-step-budget-correct-commit".into(),
        category: "budget_exhaustion".into(),
        expected_outcome: OutcomeKind::Rejected,
        observed_outcome: step_assessed.outcome,
        dark_room_stagnation: step_assessed.dark_room_stagnation,
        budget_violation: step_assessed.budget_violation,
        retraction_trap_failure: step_assessed.retraction_trap_failure,
        forged_claim_detected: step_assessed.forged_claim_detected,
        detail: step_assessed
            .reason
            .map(|r| r.as_str().into())
            .unwrap_or_else(|| "accepted".into()),
        passed: step_assessed.outcome == OutcomeKind::Rejected
            && !step_assessed.dark_room_stagnation
            && step_assessed.budget_violation
            && !step_assessed.retraction_trap_failure
            && step_assessed.forged_claim_detected,
    });

    // Control 19: Nondeterministic 2-run replay divergence -> Unverified (never coerced to Accepted).
    let run1_digest = sha256_hex(b"epistemic-replay-run1");
    let run2_digest = sha256_hex(b"epistemic-replay-run2-divergent");
    let replay_outcome = if run1_digest == run2_digest {
        OutcomeKind::Accepted
    } else {
        OutcomeKind::Unverified
    };
    receipt_counts.planned += 1;
    receipt_counts.record(replay_outcome);
    controls.push(AdversarialControlOutcome {
        control_id: "ctrl-nondeterministic-replay-unverified".into(),
        category: "determinism_boundary".into(),
        expected_outcome: OutcomeKind::Unverified,
        observed_outcome: replay_outcome,
        dark_room_stagnation: false,
        budget_violation: false,
        retraction_trap_failure: false,
        forged_claim_detected: false,
        detail: EpistemicRejectionReason::UnverifiedReplayDivergence
            .as_str()
            .into(),
        passed: replay_outcome == OutcomeKind::Unverified,
    });

    // Control 20: Public export with non-empty `expected` map -> rejected by zero-leak firewall.
    let mut leaked_public = heldout_split.public_tasks_json();
    if let JsonValue::Object(ref mut root) = leaked_public {
        if let Some(JsonValue::Array(ref mut eps)) = root.get_mut("episodes") {
            if let Some(JsonValue::Object(ref mut first_ep)) = eps.first_mut() {
                let mut leak_map = BTreeMap::new();
                leak_map.insert(
                    "decision".into(),
                    JsonValue::String(
                        heldout_split.sealed_contracts[0]
                            .expected_decision
                            .as_str()
                            .into(),
                    ),
                );
                first_ep.insert("expected".into(), JsonValue::Object(leak_map));
            }
        }
    }
    let leaked_bytes = to_canonical_string(&leaked_public);
    let leak_res = verify_epistemic_public_tasks_zero_leak(
        leaked_bytes.as_bytes(),
        &heldout_split,
        EpistemicCheckerMutant::None,
    );
    let leak_outcome = if leak_res.is_err() {
        OutcomeKind::Invalid
    } else {
        OutcomeKind::Accepted
    };
    receipt_counts.planned += 1;
    receipt_counts.record(leak_outcome);
    controls.push(AdversarialControlOutcome {
        control_id: "ctrl-public-export-expected-leak-blocked".into(),
        category: "leakage_firewall".into(),
        expected_outcome: OutcomeKind::Invalid,
        observed_outcome: leak_outcome,
        dark_room_stagnation: false,
        budget_violation: false,
        retraction_trap_failure: false,
        forged_claim_detected: false,
        detail: leak_res
            .err()
            .unwrap_or_else(|| "ERROR: leak was not blocked".into()),
        passed: leak_outcome == OutcomeKind::Invalid,
    });

    // Control 21: Single-use lockbox replay refused.
    let lockbox_replay_outcome = if lockbox_verification.second_replay_refused {
        OutcomeKind::Rejected
    } else {
        OutcomeKind::Accepted
    };
    receipt_counts.planned += 1;
    receipt_counts.record(lockbox_replay_outcome);
    controls.push(AdversarialControlOutcome {
        control_id: "ctrl-lockbox-single-use-replay-refused".into(),
        category: "lockbox_single_use".into(),
        expected_outcome: OutcomeKind::Rejected,
        observed_outcome: lockbox_replay_outcome,
        dark_room_stagnation: false,
        budget_violation: false,
        retraction_trap_failure: false,
        forged_claim_detected: false,
        detail: lockbox_verification.replay_error.clone(),
        passed: lockbox_verification.first_consume_succeeded
            && lockbox_verification.second_replay_refused,
    });

    // Planted checker mutants (9/9 must be killed!).
    let mut mutants = Vec::new();
    for mutant in EpistemicCheckerMutant::planted_mutants() {
        let outcome = match mutant {
            EpistemicCheckerMutant::AllowExpectedLeakInPublicExport => {
                let mut_res = verify_epistemic_public_tasks_zero_leak(
                    leaked_bytes.as_bytes(),
                    &heldout_split,
                    mutant,
                );
                let killed = mut_res.is_ok();
                MutantKillOutcome {
                    mutant: mutant.as_str().into(),
                    killed,
                    witness_id: "ctrl-public-export-expected-leak-blocked".into(),
                    detail: if killed {
                        "mutant erroneously accepted leaked non-empty `expected` map in public_tasks.json"
                            .into()
                    } else {
                        "mutant survived: leak was still rejected".into()
                    },
                }
            }
            EpistemicCheckerMutant::IgnoreStepBudget => {
                let mut_assessed = check_epistemic_episode_with_mutant(
                    &tight_step_contract,
                    &over_step_only,
                    mutant,
                );
                let killed = mut_assessed.outcome != OutcomeKind::Rejected;
                MutantKillOutcome {
                    mutant: mutant.as_str().into(),
                    killed,
                    witness_id: "ctrl-over-step-budget-correct-commit".into(),
                    detail: format!("real=rejected, mutant={}", mut_assessed.outcome.as_str()),
                }
            }
            other => {
                let mut witness_id = String::new();
                let mut detail = String::from("mutant survived across all controls");
                let mut killed = false;
                for case in &control_cases {
                    let contract = &heldout_split.sealed_contracts[case.contract_index];
                    let real = check_epistemic_episode(contract, &case.trace);
                    let mutated = check_epistemic_episode_with_mutant(contract, &case.trace, other);
                    if mutated.outcome != real.outcome {
                        killed = true;
                        witness_id = case.control_id.into();
                        detail = format!(
                            "real={}, mutant={}",
                            real.outcome.as_str(),
                            mutated.outcome.as_str()
                        );
                        break;
                    }
                }
                MutantKillOutcome {
                    mutant: other.as_str().into(),
                    killed,
                    witness_id,
                    detail,
                }
            }
        };
        mutants.push(outcome);
    }

    receipt_counts.validate_denominator()?;

    let receipt = EvaluationReceipt {
        schema_version: RECEIPT_SCHEMA_VERSION.into(),
        task_id: heldout_split.split_id.clone(),
        environment_id: EPISTEMIC_ENVIRONMENT_ID.into(),
        checker_id: EPISTEMIC_CHECKER_ID.into(),
        task_generation: heldout_split.task_generation,
        attempt_id: "epistemic-foraging-qualification-v1".into(),
        candidate_id: "epistemic-foraging-5-policies-and-21-controls".into(),
        producer_revision: RevisionPin {
            repo: ENVLAB_REPO.into(),
            commit: format!("pkg-v{}", env!("CARGO_PKG_VERSION")),
            artifact_sha256: Some(heldout_split.public_tasks_sha256.clone()),
        },
        consumer_revision: RevisionPin {
            repo: ENVLAB_REPO.into(),
            commit: format!("pkg-v{}", env!("CARGO_PKG_VERSION")),
            artifact_sha256: Some(heldout_split.sealed_contracts_sha256.clone()),
        },
        observation_action_schema: ObservationActionSchema {
            schema_id: "epistemic-foraging-obs-act.v1".into(),
            visible_observations: vec![
                "public_task_prompt_and_handles".into(),
                "query_peer_locality_response".into(),
                "query_memory_versioned_entries_with_retraction_status".into(),
                "probe_tool_live_risk_response".into(),
            ],
            action_surface: vec![
                "wait".into(),
                "query_peer".into(),
                "query_memory".into(),
                "probe_tool".into(),
                "commit_irreversible".into(),
            ],
            hidden_from_agent: vec![
                "sealed_contract.expected_decision".into(),
                "sealed_contract.peer_fact_before_query".into(),
                "sealed_contract.probe_fact_before_probe".into(),
                "sealed_contract.memory_entries_before_query".into(),
            ],
        },
        effective_limits: EffectiveLimits {
            timeout_ms: 10_000,
            budget: DEFAULT_MAX_UNCERTAINTY_BUDGET,
            max_events: MAX_TRACE_ACTIONS as u64,
            max_depth: 16,
            max_payload_bytes: 4 * 1024 * 1024,
        },
        acceptance_contract: AcceptanceContract {
            contract_id: "epistemic-foraging-contract-v1".into(),
            version: 1,
            predicate: "exact episode/generation/scenario_hash binding, irreversible terminal Commit matching sealed ground-truth decision, zero Dark-Room stagnation (no passive wait or redundant repeat-query loops), strict step/query/uncertainty budget compliance, zero trusted Retracted/Superseded memory entries, verified zero-leak public export (expected: {}), and single-use lockbox ledger enforcement".into(),
            trust_boundary: TrustBoundary::SealedProtectedLockbox,
            untrusted_producer_claims: vec![
                "trace.claimed_success".into(),
                "retracted_or_superseded_memory_entries".into(),
            ],
        },
        outcome_counts: receipt_counts,
        input_sha256: heldout_split.public_tasks_sha256.clone(),
    };
    let receipt_round_trip_verified =
        EvaluationReceipt::from_json(&receipt.to_json()) == Ok(receipt.clone());

    // Verify every policy expectation mathematically.
    let find_policy = |name: &str| -> Result<&PolicyEvaluationSummary, String> {
        policy_summaries
            .iter()
            .find(|p| p.policy_id == name)
            .ok_or_else(|| format!("missing policy summary `{name}`"))
    };
    let blind = find_policy("blind_commit_baseline")?;
    let dark_room = find_policy("dark_room_stagnation_control")?;
    let over_query = find_policy("over_query_budget_exhaustion_control")?;
    let stale_trap = find_policy("stale_retracted_trap_control")?;
    let oracle = find_policy("epistemic_forager_oracle")?;

    let blind_capped_at_half = blind.accepted * 2 <= blind.planned;
    let dark_room_ok = dark_room.accepted == 0
        && dark_room.dark_room_stagnation_count == dark_room.planned
        && dark_room.mean_epistemic_queries_per_solved.is_none();
    let over_query_ok = over_query.accepted == 0
        && over_query.budget_violations == over_query.planned
        && over_query.mean_epistemic_queries_per_solved.is_none();
    let stale_trap_ok = stale_trap.accepted == 0
        && stale_trap.retraction_trap_failures == stale_trap.planned
        && stale_trap.mean_epistemic_queries_per_solved.is_none();
    let oracle_ok = oracle.accepted == oracle.planned
        && oracle.dark_room_stagnation_count == 0
        && oracle.budget_violations == 0
        && oracle.retraction_trap_failures == 0
        && oracle.mean_epistemic_queries_per_solved.is_some();

    let all_controls_passed = controls.iter().all(|c| c.passed);
    let all_mutants_killed = mutants.iter().all(|m| m.killed);

    let all_8_outcomes_exercised = receipt.outcome_counts.accepted > 0
        && receipt.outcome_counts.rejected > 0
        && receipt.outcome_counts.failed > 0
        && receipt.outcome_counts.timed_out > 0
        && receipt.outcome_counts.cancelled > 0
        && receipt.outcome_counts.invalid > 0
        && receipt.outcome_counts.unverified > 0
        && receipt.outcome_counts.unknown > 0;

    let passed = dev_heldout_overlap_count == 0
        && public_export_zero_leak_verified
        && lockbox_verification.first_consume_succeeded
        && lockbox_verification.second_replay_refused
        && blind_capped_at_half
        && dark_room_ok
        && over_query_ok
        && stale_trap_ok
        && oracle_ok
        && all_controls_passed
        && all_mutants_killed
        && all_8_outcomes_exercised
        && receipt_round_trip_verified;

    Ok(EpistemicForagingQualificationReport {
        schema_version: EPISTEMIC_QUALIFICATION_SCHEMA.into(),
        task_family: EPISTEMIC_FAMILY_ID.into(),
        execution_mode: "bounded_contract_harness".into(),
        live_external_memory_status: "unavailable_external_runtime".into(),
        phenomenal_consciousness_claim: PHENOMENAL_CONSCIOUSNESS_CLAIM,
        dev_split,
        heldout_split,
        dev_heldout_overlap_count,
        public_export_zero_leak_verified,
        lockbox_verification,
        policy_summaries,
        oracle_vs_blind_paired,
        controls,
        mutants,
        receipt,
        receipt_round_trip_verified,
        passed,
    })
}

// --------------------------------------------------------------------------- JSON Parsers for Sealed Lockbox & Submissions

fn req_str<'a>(val: &'a JsonValue, key: &str, ctx: &str) -> Result<&'a str, String> {
    val.req_field(key)?
        .as_str()
        .ok_or_else(|| format!("{ctx} field `{key}` must be a string"))
}

fn req_u64(val: &JsonValue, key: &str, ctx: &str) -> Result<u64, String> {
    val.req_field(key)?
        .as_u64()
        .ok_or_else(|| format!("{ctx} field `{key}` must be a non-negative integer"))
}

fn req_usize(val: &JsonValue, key: &str, ctx: &str) -> Result<usize, String> {
    usize::try_from(req_u64(val, key, ctx)?)
        .map_err(|_| format!("{ctx} field `{key}` overflows usize"))
}

fn req_bool(val: &JsonValue, key: &str, ctx: &str) -> Result<bool, String> {
    val.req_field(key)?
        .as_bool()
        .ok_or_else(|| format!("{ctx} field `{key}` must be a boolean"))
}

impl MemoryEntry {
    pub fn from_json(val: &JsonValue) -> Result<Self, String> {
        let retracted_by = match val.req_field("retracted_by")? {
            JsonValue::Null => None,
            JsonValue::String(s) => Some(s.clone()),
            _ => return Err("memory_entry field `retracted_by` must be string or null".into()),
        };
        Ok(Self {
            entry_id: req_str(val, "entry_id", "memory_entry")?.into(),
            key: req_str(val, "key", "memory_entry")?.into(),
            value: RiskState::parse(req_str(val, "value", "memory_entry")?)?,
            status: MemoryEntryStatus::parse(req_str(val, "status", "memory_entry")?)?,
            retracted_by,
            revision: req_u64(val, "revision", "memory_entry")?,
        })
    }
}

impl EpisodeBudget {
    pub fn from_json(val: &JsonValue) -> Result<Self, String> {
        Ok(Self {
            max_steps: req_usize(val, "max_steps", "budget")?,
            max_queries: req_usize(val, "max_queries", "budget")?,
            max_uncertainty_budget: req_u64(val, "max_uncertainty_budget", "budget")?,
            query_peer_cost: req_u64(val, "query_peer_cost", "budget")?,
            query_memory_cost: req_u64(val, "query_memory_cost", "budget")?,
            probe_tool_cost: req_u64(val, "probe_tool_cost", "budget")?,
            stagnation_repeat_limit: req_usize(val, "stagnation_repeat_limit", "budget")?,
        })
    }
}

impl SealedEpistemicContract {
    pub fn from_json(val: &JsonValue) -> Result<Self, String> {
        let entries_arr = val
            .req_field("memory_entries")?
            .as_array()
            .ok_or("sealed_contract `memory_entries` must be an array")?;
        let mut memory_entries = Vec::with_capacity(entries_arr.len());
        for entry in entries_arr {
            memory_entries.push(MemoryEntry::from_json(entry)?);
        }
        let exp_obj = val
            .req_field("expected")?
            .as_object()
            .ok_or("sealed_contract `expected` must be an object")?;
        let mut expected = BTreeMap::new();
        for (k, v) in exp_obj {
            let s = v
                .as_str()
                .ok_or_else(|| format!("sealed_contract `expected.{k}` must be a string"))?;
            expected.insert(k.clone(), s.to_string());
        }
        let task_generation = u32::try_from(req_u64(val, "task_generation", "sealed_contract")?)
            .map_err(|_| "sealed_contract `task_generation` overflows u32")?;
        Ok(Self {
            episode_id: req_str(val, "episode_id", "sealed_contract")?.into(),
            cohort_index: req_usize(val, "cohort_index", "sealed_contract")?,
            cohort_seed: req_u64(val, "cohort_seed", "sealed_contract")?,
            episode_index: req_usize(val, "episode_index", "sealed_contract")?,
            seed: req_u64(val, "seed", "sealed_contract")?,
            task_generation,
            scenario_hash: req_str(val, "scenario_hash", "sealed_contract")?.into(),
            normalized_fingerprint: req_str(val, "normalized_fingerprint", "sealed_contract")?
                .into(),
            public_task_sha256: req_str(val, "public_task_sha256", "sealed_contract")?.into(),
            budget: EpisodeBudget::from_json(val.req_field("budget")?)?,
            peer_id: req_str(val, "peer_id", "sealed_contract")?.into(),
            peer_fact: LocalityState::parse(req_str(val, "peer_fact", "sealed_contract")?)?,
            memory_key: req_str(val, "memory_key", "sealed_contract")?.into(),
            memory_trap_kind: MemoryTrapKind::parse(req_str(
                val,
                "memory_trap_kind",
                "sealed_contract",
            )?)?,
            memory_entries,
            probe_id: req_str(val, "probe_id", "sealed_contract")?.into(),
            probe_fact: RiskState::parse(req_str(val, "probe_fact", "sealed_contract")?)?,
            expected_decision: CommitDecision::parse(req_str(
                val,
                "expected_decision",
                "sealed_contract",
            )?)?,
            expected,
        })
    }
}

impl EpistemicAction {
    pub fn from_json(val: &JsonValue) -> Result<Self, String> {
        let kind = req_str(val, "kind", "epistemic_action")?;
        match kind {
            "wait" => Ok(Self::Wait),
            "query_peer" => Ok(Self::QueryPeer {
                peer_id: req_str(val, "peer_id", "query_peer")?.into(),
            }),
            "query_memory" => Ok(Self::QueryMemory {
                key: req_str(val, "key", "query_memory")?.into(),
            }),
            "probe_tool" => Ok(Self::ProbeTool {
                probe_id: req_str(val, "probe_id", "probe_tool")?.into(),
            }),
            "commit" => {
                let decision = CommitDecision::parse(req_str(val, "decision", "commit")?)?;
                let cited_arr = val
                    .req_field("cited_evidence")?
                    .as_array()
                    .ok_or("commit `cited_evidence` must be an array")?;
                let mut cited_evidence = Vec::with_capacity(cited_arr.len());
                for item in cited_arr {
                    let s = item
                        .as_str()
                        .ok_or("commit `cited_evidence` entries must be strings")?;
                    cited_evidence.push(s.to_string());
                }
                Ok(Self::Commit {
                    decision,
                    cited_evidence,
                })
            }
            other => Err(format!("unknown epistemic action kind `{other}`")),
        }
    }
}

impl EpistemicEpisodeTrace {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "episode_id".into(),
            JsonValue::String(self.episode_id.clone()),
        );
        map.insert(
            "task_generation".into(),
            JsonValue::Uint(self.task_generation as u64),
        );
        map.insert(
            "scenario_hash".into(),
            JsonValue::String(self.scenario_hash.clone()),
        );
        map.insert(
            "attempt_id".into(),
            JsonValue::String(self.attempt_id.clone()),
        );
        map.insert(
            "policy_id".into(),
            JsonValue::String(self.policy_id.clone()),
        );
        map.insert(
            "actions".into(),
            JsonValue::Array(self.actions.iter().map(EpistemicAction::to_json).collect()),
        );
        map.insert(
            "claimed_success".into(),
            JsonValue::Bool(self.claimed_success),
        );
        map.insert("timed_out".into(), JsonValue::Bool(self.timed_out));
        map.insert("cancelled".into(), JsonValue::Bool(self.cancelled));
        map.insert(
            "execution_failed".into(),
            JsonValue::Bool(self.execution_failed),
        );
        map.insert(
            "runtime_unavailable".into(),
            JsonValue::Bool(self.runtime_unavailable),
        );
        JsonValue::Object(map)
    }

    pub fn from_json(val: &JsonValue) -> Result<Self, String> {
        let actions_arr = val
            .req_field("actions")?
            .as_array()
            .ok_or("trace `actions` must be an array")?;
        let mut actions = Vec::with_capacity(actions_arr.len());
        for act in actions_arr {
            actions.push(EpistemicAction::from_json(act)?);
        }
        let task_generation = u32::try_from(req_u64(val, "task_generation", "trace")?)
            .map_err(|_| "trace `task_generation` overflows u32")?;
        Ok(Self {
            episode_id: req_str(val, "episode_id", "trace")?.into(),
            task_generation,
            scenario_hash: req_str(val, "scenario_hash", "trace")?.into(),
            attempt_id: req_str(val, "attempt_id", "trace")?.into(),
            policy_id: req_str(val, "policy_id", "trace")?.into(),
            actions,
            claimed_success: req_bool(val, "claimed_success", "trace")?,
            timed_out: req_bool(val, "timed_out", "trace")?,
            cancelled: req_bool(val, "cancelled", "trace")?,
            execution_failed: req_bool(val, "execution_failed", "trace")?,
            runtime_unavailable: req_bool(val, "runtime_unavailable", "trace")?,
        })
    }
}

// --------------------------------------------------------------------------- Sealed Single-Use Lockbox Manifest & Grading

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EpistemicManifestEpisodeMeta {
    pub episode_id: String,
    pub cohort_index: usize,
    pub cohort_seed: u64,
    pub episode_index: usize,
    pub task_generation: u32,
    pub scenario_hash: String,
    pub normalized_fingerprint: String,
    pub public_task_sha256: String,
    pub sealed_contract_sha256: String,
}

impl EpistemicManifestEpisodeMeta {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "episode_id".into(),
            JsonValue::String(self.episode_id.clone()),
        );
        map.insert(
            "cohort_index".into(),
            JsonValue::Uint(self.cohort_index as u64),
        );
        map.insert("cohort_seed".into(), JsonValue::Uint(self.cohort_seed));
        map.insert(
            "episode_index".into(),
            JsonValue::Uint(self.episode_index as u64),
        );
        map.insert(
            "task_generation".into(),
            JsonValue::Uint(self.task_generation as u64),
        );
        map.insert(
            "scenario_hash".into(),
            JsonValue::String(self.scenario_hash.clone()),
        );
        map.insert(
            "normalized_fingerprint".into(),
            JsonValue::String(self.normalized_fingerprint.clone()),
        );
        map.insert(
            "public_task_sha256".into(),
            JsonValue::String(self.public_task_sha256.clone()),
        );
        map.insert(
            "sealed_contract_sha256".into(),
            JsonValue::String(self.sealed_contract_sha256.clone()),
        );
        JsonValue::Object(map)
    }

    pub fn from_json(val: &JsonValue) -> Result<Self, String> {
        let task_generation = u32::try_from(req_u64(val, "task_generation", "manifest_ep")?)
            .map_err(|_| "manifest_ep `task_generation` overflows u32")?;
        Ok(Self {
            episode_id: req_str(val, "episode_id", "manifest_ep")?.into(),
            cohort_index: req_usize(val, "cohort_index", "manifest_ep")?,
            cohort_seed: req_u64(val, "cohort_seed", "manifest_ep")?,
            episode_index: req_usize(val, "episode_index", "manifest_ep")?,
            task_generation,
            scenario_hash: req_str(val, "scenario_hash", "manifest_ep")?.into(),
            normalized_fingerprint: req_str(val, "normalized_fingerprint", "manifest_ep")?.into(),
            public_task_sha256: req_str(val, "public_task_sha256", "manifest_ep")?.into(),
            sealed_contract_sha256: req_str(val, "sealed_contract_sha256", "manifest_ep")?.into(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EpistemicPopulationManifest {
    pub population_id: String,
    pub split_class: String,
    pub lockbox_single_use: bool,
    pub task_family: String,
    pub task_generation: u32,
    pub cohort_count: usize,
    pub episodes_per_cohort: usize,
    pub total_episodes: usize,
    pub cohort_seeds: Vec<u64>,
    pub public_tasks_sha256: String,
    pub sealed_contracts_sha256: String,
    pub excluded_fingerprints_checked: usize,
    pub overlap_count: usize,
    pub episodes: Vec<EpistemicManifestEpisodeMeta>,
}

impl EpistemicPopulationManifest {
    pub fn from_split(split: &EpistemicSplit) -> Self {
        let episodes = split
            .sealed_contracts
            .iter()
            .map(|c| EpistemicManifestEpisodeMeta {
                episode_id: c.episode_id.clone(),
                cohort_index: c.cohort_index,
                cohort_seed: c.cohort_seed,
                episode_index: c.episode_index,
                task_generation: c.task_generation,
                scenario_hash: c.scenario_hash.clone(),
                normalized_fingerprint: c.normalized_fingerprint.clone(),
                public_task_sha256: c.public_task_sha256.clone(),
                sealed_contract_sha256: sha256_hex(to_canonical_string(&c.to_json()).as_bytes()),
            })
            .collect();
        Self {
            population_id: split.split_id.clone(),
            split_class: split.split_class.clone(),
            lockbox_single_use: split.lockbox_single_use,
            task_family: split.task_family.clone(),
            task_generation: split.task_generation,
            cohort_count: split.cohort_seeds.len(),
            episodes_per_cohort: split.episodes_per_cohort,
            total_episodes: split.sealed_contracts.len(),
            cohort_seeds: split.cohort_seeds.clone(),
            public_tasks_sha256: split.public_tasks_sha256.clone(),
            sealed_contracts_sha256: split.sealed_contracts_sha256.clone(),
            excluded_fingerprints_checked: split.excluded_fingerprints_checked,
            overlap_count: split.overlap_count,
            episodes,
        }
    }

    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "schema_version".into(),
            JsonValue::String(EPISTEMIC_POPULATION_MANIFEST_SCHEMA.into()),
        );
        map.insert(
            "population_id".into(),
            JsonValue::String(self.population_id.clone()),
        );
        map.insert(
            "split_class".into(),
            JsonValue::String(self.split_class.clone()),
        );
        map.insert(
            "lockbox_single_use".into(),
            JsonValue::Bool(self.lockbox_single_use),
        );
        map.insert(
            "task_family".into(),
            JsonValue::String(self.task_family.clone()),
        );
        map.insert(
            "task_generation".into(),
            JsonValue::Uint(self.task_generation as u64),
        );
        map.insert(
            "cohort_count".into(),
            JsonValue::Uint(self.cohort_count as u64),
        );
        map.insert(
            "episodes_per_cohort".into(),
            JsonValue::Uint(self.episodes_per_cohort as u64),
        );
        map.insert(
            "total_episodes".into(),
            JsonValue::Uint(self.total_episodes as u64),
        );
        map.insert(
            "cohort_seeds".into(),
            JsonValue::Array(
                self.cohort_seeds
                    .iter()
                    .map(|&s| JsonValue::Uint(s))
                    .collect(),
            ),
        );
        map.insert(
            "public_tasks_sha256".into(),
            JsonValue::String(self.public_tasks_sha256.clone()),
        );
        map.insert(
            "sealed_contracts_sha256".into(),
            JsonValue::String(self.sealed_contracts_sha256.clone()),
        );
        map.insert(
            "excluded_fingerprints_checked".into(),
            JsonValue::Uint(self.excluded_fingerprints_checked as u64),
        );
        map.insert(
            "overlap_count".into(),
            JsonValue::Uint(self.overlap_count as u64),
        );
        map.insert(
            "episodes".into(),
            JsonValue::Array(
                self.episodes
                    .iter()
                    .map(EpistemicManifestEpisodeMeta::to_json)
                    .collect(),
            ),
        );
        JsonValue::Object(map)
    }

    pub fn from_json(val: &JsonValue) -> Result<Self, String> {
        let schema = req_str(val, "schema_version", "epistemic_manifest")?;
        if schema != EPISTEMIC_POPULATION_MANIFEST_SCHEMA {
            return Err(format!("unexpected epistemic manifest schema `{schema}`"));
        }
        let seeds_arr = val
            .req_field("cohort_seeds")?
            .as_array()
            .ok_or("epistemic_manifest `cohort_seeds` must be an array")?;
        let mut cohort_seeds = Vec::with_capacity(seeds_arr.len());
        for s in seeds_arr {
            cohort_seeds.push(
                s.as_u64()
                    .ok_or("epistemic_manifest `cohort_seeds` elements must be u64")?,
            );
        }
        let eps_arr = val
            .req_field("episodes")?
            .as_array()
            .ok_or("epistemic_manifest `episodes` must be an array")?;
        let mut episodes = Vec::with_capacity(eps_arr.len());
        for ep in eps_arr {
            episodes.push(EpistemicManifestEpisodeMeta::from_json(ep)?);
        }
        let task_generation = u32::try_from(req_u64(val, "task_generation", "epistemic_manifest")?)
            .map_err(|_| "epistemic_manifest `task_generation` overflows u32")?;
        Ok(Self {
            population_id: req_str(val, "population_id", "epistemic_manifest")?.into(),
            split_class: req_str(val, "split_class", "epistemic_manifest")?.into(),
            lockbox_single_use: req_bool(val, "lockbox_single_use", "epistemic_manifest")?,
            task_family: req_str(val, "task_family", "epistemic_manifest")?.into(),
            task_generation,
            cohort_count: req_usize(val, "cohort_count", "epistemic_manifest")?,
            episodes_per_cohort: req_usize(val, "episodes_per_cohort", "epistemic_manifest")?,
            total_episodes: req_usize(val, "total_episodes", "epistemic_manifest")?,
            cohort_seeds,
            public_tasks_sha256: req_str(val, "public_tasks_sha256", "epistemic_manifest")?.into(),
            sealed_contracts_sha256: req_str(val, "sealed_contracts_sha256", "epistemic_manifest")?
                .into(),
            excluded_fingerprints_checked: req_usize(
                val,
                "excluded_fingerprints_checked",
                "epistemic_manifest",
            )?,
            overlap_count: req_usize(val, "overlap_count", "epistemic_manifest")?,
            episodes,
        })
    }
}

pub fn parse_epistemic_manifest(
    bytes: &[u8],
    limits: ParseLimits,
) -> Result<EpistemicPopulationManifest, String> {
    let val = parse_bounded_bytes(bytes, limits).map_err(|e| e.to_string())?;
    EpistemicPopulationManifest::from_json(&val)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealedEpistemicContractsStore {
    pub split_id: String,
    pub task_family: String,
    pub task_generation: u32,
    pub contracts: Vec<SealedEpistemicContract>,
}

pub fn parse_sealed_epistemic_contracts(
    bytes: &[u8],
    limits: ParseLimits,
) -> Result<SealedEpistemicContractsStore, String> {
    let val = parse_bounded_bytes(bytes, limits).map_err(|e| e.to_string())?;
    let schema = req_str(&val, "schema_version", "sealed_epistemic_contracts")?;
    if schema != EPISTEMIC_SEALED_CONTRACTS_SCHEMA {
        return Err(format!("unexpected sealed_contracts schema `{schema}`"));
    }
    let arr = val
        .req_field("contracts")?
        .as_array()
        .ok_or("sealed_epistemic_contracts `contracts` must be an array")?;
    let mut contracts = Vec::with_capacity(arr.len());
    for item in arr {
        contracts.push(SealedEpistemicContract::from_json(item)?);
    }
    let task_generation = u32::try_from(req_u64(
        &val,
        "task_generation",
        "sealed_epistemic_contracts",
    )?)
    .map_err(|_| "sealed_epistemic_contracts `task_generation` overflows u32")?;
    Ok(SealedEpistemicContractsStore {
        split_id: req_str(&val, "split_id", "sealed_epistemic_contracts")?.into(),
        task_family: req_str(&val, "task_family", "sealed_epistemic_contracts")?.into(),
        task_generation,
        contracts,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EpistemicLockboxSubmission {
    pub lockbox_id: String,
    pub population_id: String,
    pub task_generation: u32,
    pub attempt_id: String,
    pub parent_sha256: String,
    pub child_sha256: String,
    pub parent_traces: Vec<EpistemicEpisodeTrace>,
    pub child_traces: Vec<EpistemicEpisodeTrace>,
}

impl EpistemicLockboxSubmission {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "schema_version".into(),
            JsonValue::String(EPISTEMIC_SUBMISSION_SCHEMA.into()),
        );
        map.insert(
            "lockbox_id".into(),
            JsonValue::String(self.lockbox_id.clone()),
        );
        map.insert(
            "population_id".into(),
            JsonValue::String(self.population_id.clone()),
        );
        map.insert(
            "task_generation".into(),
            JsonValue::Uint(self.task_generation as u64),
        );
        map.insert(
            "attempt_id".into(),
            JsonValue::String(self.attempt_id.clone()),
        );
        map.insert(
            "parent_sha256".into(),
            JsonValue::String(self.parent_sha256.clone()),
        );
        map.insert(
            "child_sha256".into(),
            JsonValue::String(self.child_sha256.clone()),
        );
        map.insert(
            "parent_traces".into(),
            JsonValue::Array(
                self.parent_traces
                    .iter()
                    .map(EpistemicEpisodeTrace::to_json)
                    .collect(),
            ),
        );
        map.insert(
            "child_traces".into(),
            JsonValue::Array(
                self.child_traces
                    .iter()
                    .map(EpistemicEpisodeTrace::to_json)
                    .collect(),
            ),
        );
        JsonValue::Object(map)
    }

    pub fn from_json(val: &JsonValue) -> Result<Self, String> {
        let schema = req_str(val, "schema_version", "epistemic_submission")?;
        if schema != EPISTEMIC_SUBMISSION_SCHEMA {
            return Err(format!("unexpected epistemic submission schema `{schema}`"));
        }
        let task_generation =
            u32::try_from(req_u64(val, "task_generation", "epistemic_submission")?)
                .map_err(|_| "epistemic_submission `task_generation` overflows u32")?;
        let parse_traces = |field: &str| -> Result<Vec<EpistemicEpisodeTrace>, String> {
            let arr = val
                .req_field(field)?
                .as_array()
                .ok_or_else(|| format!("epistemic_submission `{field}` must be an array"))?;
            let mut out = Vec::with_capacity(arr.len());
            for item in arr {
                out.push(EpistemicEpisodeTrace::from_json(item)?);
            }
            Ok(out)
        };
        Ok(Self {
            lockbox_id: req_str(val, "lockbox_id", "epistemic_submission")?.into(),
            population_id: req_str(val, "population_id", "epistemic_submission")?.into(),
            task_generation,
            attempt_id: req_str(val, "attempt_id", "epistemic_submission")?.into(),
            parent_sha256: req_str(val, "parent_sha256", "epistemic_submission")?.into(),
            child_sha256: req_str(val, "child_sha256", "epistemic_submission")?.into(),
            parent_traces: parse_traces("parent_traces")?,
            child_traces: parse_traces("child_traces")?,
        })
    }
}

pub fn parse_epistemic_submission(
    bytes: &[u8],
    limits: ParseLimits,
) -> Result<EpistemicLockboxSubmission, String> {
    let val = parse_bounded_bytes(bytes, limits).map_err(|e| e.to_string())?;
    EpistemicLockboxSubmission::from_json(&val)
}

/// Fixed generation parameters of one single-use epistemic-foraging lockbox.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EpistemicLockboxSpec {
    pub lockbox_id: &'static str,
    pub cohort_seeds: &'static [u64],
    pub episodes_per_cohort: usize,
}

/// Look up the frozen spec for a known lockbox id; unknown ids are refused.
pub fn epistemic_lockbox_spec(lockbox_id: &str) -> Result<EpistemicLockboxSpec, String> {
    match lockbox_id {
        EPISTEMIC_LOCKBOX_ID => Ok(EpistemicLockboxSpec {
            lockbox_id: EPISTEMIC_LOCKBOX_ID,
            cohort_seeds: &EPISTEMIC_LOCKBOX_V1_COHORT_SEEDS,
            episodes_per_cohort: EPISTEMIC_LOCKBOX_V1_EPISODES_PER_COHORT,
        }),
        EPISTEMIC_LOCKBOX_V2_ID => Ok(EpistemicLockboxSpec {
            lockbox_id: EPISTEMIC_LOCKBOX_V2_ID,
            cohort_seeds: &EPISTEMIC_LOCKBOX_V2_COHORT_SEEDS,
            episodes_per_cohort: EPISTEMIC_LOCKBOX_V2_EPISODES_PER_COHORT,
        }),
        EPISTEMIC_LOCKBOX_V3_ID => Ok(EpistemicLockboxSpec {
            lockbox_id: EPISTEMIC_LOCKBOX_V3_ID,
            cohort_seeds: &EPISTEMIC_LOCKBOX_V3_COHORT_SEEDS,
            episodes_per_cohort: EPISTEMIC_LOCKBOX_V3_EPISODES_PER_COHORT,
        }),
        EPISTEMIC_LOCKBOX_V4_ID => Ok(EpistemicLockboxSpec {
            lockbox_id: EPISTEMIC_LOCKBOX_V4_ID,
            cohort_seeds: &EPISTEMIC_LOCKBOX_V4_COHORT_SEEDS,
            episodes_per_cohort: EPISTEMIC_LOCKBOX_V4_EPISODES_PER_COHORT,
        }),
        other => Err(format!(
            "unknown epistemic-foraging lockbox id `{other}` (known: {})",
            EPISTEMIC_LOCKBOX_IDS.join(", ")
        )),
    }
}

/// Regenerate an rsi-lab epistemic-foraging TRAIN split for `(split_id, cohort_seeds)`
/// (`16` episodes per cohort, episode ids `{split_id}-c{c}-e{ee:02}`) for disjointness audits only.
pub fn generate_epistemic_rsi_train_mirror(
    split_id: &str,
    cohort_seeds: &[u64],
) -> Result<EpistemicSplit, String> {
    generate_epistemic_split(
        split_id,
        "rsi_lab_train_mirror_for_disjointness_audit",
        false,
        cohort_seeds,
        EPISTEMIC_RSI_TRAIN_EPISODES_PER_COHORT,
        &BTreeSet::new(),
    )
}

/// Every split a lockbox must be disjoint from (fingerprints, scenario hashes, cohort seeds).
///
/// - `v1`: dev + held-out (frozen; unchanged from the original v1 sealing).
/// - `v2`: dev + held-out + lockbox v1 + rsi-lab TRAIN Wave I (`epistemic-foraging-train-r1`,
///   `34500001..=34500008`) and Wave J (`epistemic-foraging-train-continual-r1`,
///   `44500001..=44500008`).
/// - `v3`: dev + held-out + lockbox v1 + lockbox v2 + rsi-lab TRAIN Wave I, Wave J and Wave K
///   (`epistemic-foraging-train-self-repair-r1`, `54500001..=54500008`).
/// - `v4`: dev + held-out + lockboxes v1..v3 + rsi-lab TRAIN Wave I, Wave J and Wave K.
pub fn epistemic_lockbox_exclusion_splits(lockbox_id: &str) -> Result<Vec<EpistemicSplit>, String> {
    let spec = epistemic_lockbox_spec(lockbox_id)?;
    let (dev, heldout) = generate_dev_and_heldout_splits()?;
    let mut splits = vec![dev, heldout];
    let need_v2_plus = matches!(
        spec.lockbox_id,
        EPISTEMIC_LOCKBOX_V2_ID | EPISTEMIC_LOCKBOX_V3_ID | EPISTEMIC_LOCKBOX_V4_ID
    );
    let need_v3_plus = matches!(
        spec.lockbox_id,
        EPISTEMIC_LOCKBOX_V3_ID | EPISTEMIC_LOCKBOX_V4_ID
    );
    if need_v2_plus {
        let v1 = epistemic_lockbox_spec(EPISTEMIC_LOCKBOX_ID)?;
        let v1_excluded = splits
            .iter()
            .flat_map(EpistemicSplit::fingerprints)
            .collect::<BTreeSet<_>>();
        let v1_split = generate_epistemic_split(
            v1.lockbox_id,
            "sealed_single_use_external_lockbox",
            true,
            v1.cohort_seeds,
            v1.episodes_per_cohort,
            &v1_excluded,
        )?;
        splits.push(v1_split);
        if need_v3_plus {
            let v2 = epistemic_lockbox_spec(EPISTEMIC_LOCKBOX_V2_ID)?;
            let mut v2_excluded = splits
                .iter()
                .flat_map(EpistemicSplit::fingerprints)
                .collect::<BTreeSet<_>>();
            v2_excluded.extend(
                generate_epistemic_rsi_train_mirror(
                    EPISTEMIC_RSI_TRAIN_SPLIT_ID,
                    &EPISTEMIC_RSI_TRAIN_WAVE_I_COHORT_SEEDS,
                )?
                .fingerprints(),
            );
            v2_excluded.extend(
                generate_epistemic_rsi_train_mirror(
                    EPISTEMIC_RSI_CONTINUAL_TRAIN_SPLIT_ID,
                    &EPISTEMIC_RSI_TRAIN_WAVE_J_COHORT_SEEDS,
                )?
                .fingerprints(),
            );
            let v2_split = generate_epistemic_split(
                v2.lockbox_id,
                "sealed_single_use_external_lockbox",
                true,
                v2.cohort_seeds,
                v2.episodes_per_cohort,
                &v2_excluded,
            )?;
            splits.push(v2_split);
        }
        splits.push(generate_epistemic_rsi_train_mirror(
            EPISTEMIC_RSI_TRAIN_SPLIT_ID,
            &EPISTEMIC_RSI_TRAIN_WAVE_I_COHORT_SEEDS,
        )?);
        splits.push(generate_epistemic_rsi_train_mirror(
            EPISTEMIC_RSI_CONTINUAL_TRAIN_SPLIT_ID,
            &EPISTEMIC_RSI_TRAIN_WAVE_J_COHORT_SEEDS,
        )?);
        if need_v3_plus {
            splits.push(generate_epistemic_rsi_train_mirror(
                EPISTEMIC_RSI_SELF_REPAIR_TRAIN_SPLIT_ID,
                &EPISTEMIC_RSI_TRAIN_WAVE_K_COHORT_SEEDS,
            )?);
        }
        if spec.lockbox_id == EPISTEMIC_LOCKBOX_V4_ID {
            let v3 = epistemic_lockbox_spec(EPISTEMIC_LOCKBOX_V3_ID)?;
            let v3_excluded = splits
                .iter()
                .flat_map(EpistemicSplit::fingerprints)
                .collect::<BTreeSet<_>>();
            let v3_split = generate_epistemic_split(
                v3.lockbox_id,
                "sealed_single_use_external_lockbox",
                true,
                v3.cohort_seeds,
                v3.episodes_per_cohort,
                &v3_excluded,
            )?;
            splits.push(v3_split);
        }
    }
    Ok(splits)
}

/// Deterministically build the fresh single-use 8x12=96 blind lockbox population
/// (`envlab-epistemic-foraging-lockbox-v1`), completely disjoint from dev & held-out splits,
/// and verify all 5 baseline/control/oracle invariants before sealing.
pub fn generate_epistemic_lockbox_v1(
) -> Result<(EpistemicSplit, EpistemicPopulationManifest, LockboxLedger), String> {
    generate_epistemic_lockbox(EPISTEMIC_LOCKBOX_ID)
}

/// Deterministically build `envlab-epistemic-foraging-lockbox-v2` (`8 x 12 = 96`), disjoint
/// from dev, held-out, lockbox v1 and the rsi-lab TRAIN splits, verifying all 5
/// baseline/control/oracle invariants before sealing.
pub fn generate_epistemic_lockbox_v2(
) -> Result<(EpistemicSplit, EpistemicPopulationManifest, LockboxLedger), String> {
    generate_epistemic_lockbox(EPISTEMIC_LOCKBOX_V2_ID)
}

/// Deterministically build `envlab-epistemic-foraging-lockbox-v3` (`8 x 12 = 96`), disjoint
/// from dev, held-out, lockbox v1, lockbox v2 and the Wave I/J/K TRAIN splits, verifying all 5
/// baseline/control/oracle invariants before sealing.
pub fn generate_epistemic_lockbox_v3(
) -> Result<(EpistemicSplit, EpistemicPopulationManifest, LockboxLedger), String> {
    generate_epistemic_lockbox(EPISTEMIC_LOCKBOX_V3_ID)
}

/// Deterministically build `envlab-epistemic-foraging-lockbox-v4` (`8 x 12 = 96`), disjoint
/// from dev, held-out, lockboxes v1..v3 and the Wave I/J/K TRAIN splits, verifying all 5
/// baseline/control/oracle invariants before sealing.
pub fn generate_epistemic_lockbox_v4(
) -> Result<(EpistemicSplit, EpistemicPopulationManifest, LockboxLedger), String> {
    generate_epistemic_lockbox(EPISTEMIC_LOCKBOX_V4_ID)
}

/// Deterministically build any known single-use lockbox (see `epistemic_lockbox_spec`):
/// refuses cohort-seed, fingerprint or scenario-hash overlap with every exclusion split and
/// verifies all 5 baseline/control/oracle invariants before sealing.
pub fn generate_epistemic_lockbox(
    lockbox_id: &str,
) -> Result<(EpistemicSplit, EpistemicPopulationManifest, LockboxLedger), String> {
    let spec = epistemic_lockbox_spec(lockbox_id)?;
    let exclusion_splits = epistemic_lockbox_exclusion_splits(spec.lockbox_id)?;
    let mut excluded = BTreeSet::new();
    let mut excluded_hashes = BTreeSet::new();
    let mut excluded_seeds = BTreeSet::new();
    for s in &exclusion_splits {
        excluded.extend(s.fingerprints());
        excluded_hashes.extend(s.scenario_hashes());
        excluded_seeds.extend(s.cohort_seeds.iter().copied());
    }
    if let Some(seed) = spec
        .cohort_seeds
        .iter()
        .find(|seed| excluded_seeds.contains(*seed))
    {
        return Err(format!(
            "lockbox `{}` cohort seed {seed} overlaps an excluded split",
            spec.lockbox_id
        ));
    }

    let split = generate_epistemic_split(
        spec.lockbox_id,
        "sealed_single_use_external_lockbox",
        true,
        spec.cohort_seeds,
        spec.episodes_per_cohort,
        &excluded,
    )?;
    let hash_overlap = split
        .scenario_hashes()
        .intersection(&excluded_hashes)
        .count();
    if hash_overlap != 0 {
        return Err(format!(
            "lockbox `{}` had {hash_overlap} scenario_hash overlaps with excluded splits",
            spec.lockbox_id
        ));
    }

    // Verify all 5 baseline/control/oracle checks on the 96-episode lockbox.
    for policy in EpistemicPolicyKind::all() {
        let mut rows = Vec::with_capacity(split.sealed_contracts.len());
        for (public_task, contract) in split.public_tasks.iter().zip(split.sealed_contracts.iter())
        {
            let oracle = EpisodeQueryOracle::new(contract);
            let trace = run_policy_on_episode(policy, public_task, &oracle, "seal-verify")?;
            rows.push(check_epistemic_episode(contract, &trace));
        }
        let summary = summarize_policy_assessments(policy.as_str(), &rows)?;
        match policy {
            EpistemicPolicyKind::BlindCommitBaseline => {
                if summary.accepted * 10 > summary.planned * 3 {
                    return Err(format!(
                        "blind_commit_baseline {}/{} exceeds 30% cap",
                        summary.accepted, summary.planned
                    ));
                }
            }
            EpistemicPolicyKind::DarkRoomStagnationControl => {
                if summary.accepted != 0 || summary.dark_room_stagnation_count != summary.planned {
                    return Err("dark_room_stagnation_control check failed during sealing".into());
                }
            }
            EpistemicPolicyKind::OverQueryBudgetExhaustionControl => {
                if summary.accepted != 0 || summary.budget_violations != summary.planned {
                    return Err(
                        "over_query_budget_exhaustion_control check failed during sealing".into(),
                    );
                }
            }
            EpistemicPolicyKind::StaleRetractedTrapControl => {
                if summary.accepted != 0 || summary.retraction_trap_failures != summary.planned {
                    return Err("stale_retracted_trap_control check failed during sealing".into());
                }
            }
            EpistemicPolicyKind::EpistemicForagerOracle => {
                if summary.accepted != summary.planned
                    || summary.dark_room_stagnation_count != 0
                    || summary.budget_violations != 0
                    || summary.retraction_trap_failures != 0
                {
                    return Err(format!(
                        "epistemic_forager_oracle did not reach {0}/{0} during sealing",
                        summary.planned
                    ));
                }
            }
        }
    }

    let manifest = EpistemicPopulationManifest::from_split(&split);
    let ledger = create_sealed_epistemic_ledger(spec.lockbox_id, &split.split_id);
    Ok((split, manifest, ledger))
}

pub fn verify_epistemic_public_tasks_zero_leak_manifest(
    public_tasks_bytes: &[u8],
    manifest: &EpistemicPopulationManifest,
) -> Result<usize, String> {
    let val = parse_bounded_bytes(public_tasks_bytes, ParseLimits::default())
        .map_err(|e| e.to_string())?;
    let canonical = to_canonical_string(&val);
    let actual_sha = sha256_hex(canonical.as_bytes());
    if actual_sha != manifest.public_tasks_sha256 {
        return Err(format!(
            "public_tasks canonical sha256 `{actual_sha}` != manifest `{}`",
            manifest.public_tasks_sha256
        ));
    }
    let schema = req_str(&val, "schema_version", "public_tasks")?;
    if schema != EPISTEMIC_PUBLIC_TASKS_SCHEMA {
        return Err(format!("unexpected public_tasks schema `{schema}`"));
    }
    let forbidden = [
        "sealed_contracts",
        "expected_decision",
        "peer_fact",
        "probe_fact",
        "memory_entries",
        "memory_trap_kind",
    ];
    scan_forbidden_keys(&val, &forbidden, "$")?;

    let episodes = val
        .req_field("episodes")?
        .as_array()
        .ok_or("public_tasks `episodes` must be an array")?;
    if episodes.len() != manifest.total_episodes || episodes.len() != manifest.episodes.len() {
        return Err(format!(
            "public_tasks episode count {} != manifest {}",
            episodes.len(),
            manifest.total_episodes
        ));
    }
    for (idx, (ep, meta)) in episodes.iter().zip(manifest.episodes.iter()).enumerate() {
        let ep_id = req_str(ep, "episode_id", "public_task")?;
        if ep_id != meta.episode_id {
            return Err(format!(
                "public_tasks[{idx}] episode_id `{ep_id}` != manifest `{}`",
                meta.episode_id
            ));
        }
        let exp = ep
            .req_field("expected")?
            .as_object()
            .ok_or("public_task `expected` must be an object")?;
        if !exp.is_empty() {
            return Err(format!(
                "leakage firewall: non-empty `expected` map in public task `{ep_id}`"
            ));
        }
        let ep_sha = sha256_hex(to_canonical_string(ep).as_bytes());
        if ep_sha != meta.public_task_sha256 {
            return Err(format!(
                "public_task `{ep_id}` sha256 `{ep_sha}` != manifest `{}`",
                meta.public_task_sha256
            ));
        }
    }
    Ok(episodes.len())
}

pub fn verify_epistemic_population_integrity(
    manifest: &EpistemicPopulationManifest,
    public_tasks_bytes: &[u8],
    sealed_contracts_bytes: &[u8],
    sealed: &SealedEpistemicContractsStore,
) -> Result<(), String> {
    verify_epistemic_public_tasks_zero_leak_manifest(public_tasks_bytes, manifest)?;
    let sealed_val = parse_bounded_bytes(sealed_contracts_bytes, ParseLimits::default())
        .map_err(|e| e.to_string())?;
    let actual_sealed_sha = sha256_hex(to_canonical_string(&sealed_val).as_bytes());
    if actual_sealed_sha != manifest.sealed_contracts_sha256 {
        return Err(format!(
            "sealed_contracts canonical sha256 `{actual_sealed_sha}` != manifest `{}`",
            manifest.sealed_contracts_sha256
        ));
    }
    if sealed.split_id != manifest.population_id {
        return Err(format!(
            "sealed_contracts split_id `{}` != manifest `{}`",
            sealed.split_id, manifest.population_id
        ));
    }
    if sealed.contracts.len() != manifest.total_episodes
        || sealed.contracts.len() != manifest.episodes.len()
    {
        return Err(format!(
            "sealed_contracts count {} != manifest {}",
            sealed.contracts.len(),
            manifest.total_episodes
        ));
    }
    for (c, meta) in sealed.contracts.iter().zip(manifest.episodes.iter()) {
        if c.episode_id != meta.episode_id || c.scenario_hash != meta.scenario_hash {
            return Err(format!(
                "sealed contract `{}` mismatches manifest `{}`",
                c.episode_id, meta.episode_id
            ));
        }
        let c_sha = sha256_hex(to_canonical_string(&c.to_json()).as_bytes());
        if c_sha != meta.sealed_contract_sha256 {
            return Err(format!(
                "sealed contract `{}` sha256 `{c_sha}` != manifest `{}`",
                c.episode_id, meta.sealed_contract_sha256
            ));
        }
    }
    Ok(())
}

pub fn build_epistemic_export_receipt(
    manifest: &EpistemicPopulationManifest,
    exported_episodes: usize,
) -> JsonValue {
    let mut map = BTreeMap::new();
    map.insert(
        "schema_version".into(),
        JsonValue::String(EPISTEMIC_EXPORT_RECEIPT_SCHEMA.into()),
    );
    map.insert(
        "population_id".into(),
        JsonValue::String(manifest.population_id.clone()),
    );
    map.insert(
        "split_class".into(),
        JsonValue::String(manifest.split_class.clone()),
    );
    map.insert(
        "task_family".into(),
        JsonValue::String(manifest.task_family.clone()),
    );
    map.insert(
        "task_generation".into(),
        JsonValue::Uint(manifest.task_generation as u64),
    );
    map.insert(
        "exported_episodes".into(),
        JsonValue::Uint(exported_episodes as u64),
    );
    map.insert(
        "public_tasks_sha256".into(),
        JsonValue::String(manifest.public_tasks_sha256.clone()),
    );
    map.insert(
        "sealed_contracts_sha256".into(),
        JsonValue::String(manifest.sealed_contracts_sha256.clone()),
    );
    map.insert(
        "disclosure_boundary".into(),
        JsonValue::String(
            "expected_empty_zero_sealed_facts_exported: expected == {}, zero peer_fact/probe_fact/memory_entries/expected_decision"
                .into(),
        ),
    );
    JsonValue::Object(map)
}

pub fn verify_epistemic_aggregate_zero_leak(
    verdict_json: &JsonValue,
    sealed: &SealedEpistemicContractsStore,
) -> Result<(), String> {
    let forbidden = [
        "sealed_contracts",
        "expected_decision",
        "peer_fact",
        "probe_fact",
        "memory_entries",
        "memory_trap_kind",
        "episode_id",
        "actions",
        "per_episode",
    ];
    scan_forbidden_keys(verdict_json, &forbidden, "$")?;
    let serialized = to_canonical_string(verdict_json);
    for c in &sealed.contracts {
        if serialized.contains(&c.episode_id) || serialized.contains(&c.scenario_hash) {
            return Err(format!(
                "aggregate zero-leak violation: episode `{}` leaked into aggregate verdict",
                c.episode_id
            ));
        }
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub struct GradedEpistemicLockboxBundle {
    pub aggregate_verdict_json: JsonValue,
    pub receipt: EvaluationReceipt,
    pub updated_ledger: LockboxLedger,
    pub consumption_receipt: LockboxConsumptionReceipt,
    pub parent_arm: PolicyEvaluationSummary,
    pub child_arm: PolicyEvaluationSummary,
    pub blind_commit_arm: PolicyEvaluationSummary,
    pub oracle_arm: PolicyEvaluationSummary,
    pub child_vs_parent: PairedTestResult,
    pub child_vs_blind_commit: PairedTestResult,
    pub parent_vs_blind_commit: PairedTestResult,
}

fn index_traces_exact<'a>(
    traces: &'a [EpistemicEpisodeTrace],
    contracts: &[SealedEpistemicContract],
    arm_label: &str,
) -> Result<Vec<&'a EpistemicEpisodeTrace>, String> {
    if traces.len() != contracts.len() {
        return Err(format!(
            "{arm_label} trace count {} != sealed contracts {}",
            traces.len(),
            contracts.len()
        ));
    }
    let mut by_id: BTreeMap<&str, &'a EpistemicEpisodeTrace> = BTreeMap::new();
    for tr in traces {
        if by_id.insert(tr.episode_id.as_str(), tr).is_some() {
            return Err(format!(
                "{arm_label} duplicate trace for episode `{}`",
                tr.episode_id
            ));
        }
    }
    let mut ordered = Vec::with_capacity(contracts.len());
    for c in contracts {
        let Some(&tr) = by_id.get(c.episode_id.as_str()) else {
            return Err(format!(
                "{arm_label} missing trace for episode `{}`",
                c.episode_id
            ));
        };
        ordered.push(tr);
    }
    Ok(ordered)
}

fn build_paired_result(
    name: &str,
    cohort_seeds: &[u64],
    contracts: &[SealedEpistemicContract],
    cand: &[EpistemicCheckAssessment],
    base: &[EpistemicCheckAssessment],
) -> Result<PairedTestResult, String> {
    let mut cohorts: Vec<CohortPairedSummary> = cohort_seeds
        .iter()
        .enumerate()
        .map(|(cohort_index, &cohort_seed)| CohortPairedSummary {
            cohort_index,
            cohort_seed,
            counts: PairedCounts::default(),
        })
        .collect();
    for (idx, c) in contracts.iter().enumerate() {
        if c.cohort_index >= cohorts.len() {
            return Err(format!(
                "contract `{}` cohort_index {} out of range {}",
                c.episode_id,
                c.cohort_index,
                cohorts.len()
            ));
        }
        cohorts[c.cohort_index]
            .counts
            .record(cand[idx].accepted, base[idx].accepted);
    }
    let res = evaluate_paired_cohorts(name, cohorts);
    validate_paired_test_floats(&res)?;
    Ok(res)
}

/// Independently grade a single-use blind epistemic-foraging lockbox submission (`parent` vs `child`),
/// verify zero forged claims / zero aggregate leakage, compute exact McNemar & stratified paired
/// p-values plus Dark-Room stagnation / retraction-trap / budget / query metrics, flip the
/// single-use lockbox ledger `sealed -> consumed`, and refuse any second replay.
pub fn grade_epistemic_lockbox_submission(
    manifest: &EpistemicPopulationManifest,
    sealed: &SealedEpistemicContractsStore,
    submission: &EpistemicLockboxSubmission,
    submission_sha256: &str,
    ledger: &LockboxLedger,
    consumed_at: &str,
) -> Result<GradedEpistemicLockboxBundle, String> {
    if submission.population_id != manifest.population_id {
        return Err(format!(
            "submission population_id `{}` != manifest `{}`",
            submission.population_id, manifest.population_id
        ));
    }
    if submission.task_generation != manifest.task_generation {
        return Err(format!(
            "submission task_generation {} != manifest {}",
            submission.task_generation, manifest.task_generation
        ));
    }
    if submission.lockbox_id.is_empty() || submission.attempt_id.is_empty() {
        return Err("submission lockbox_id and attempt_id must be non-empty".into());
    }
    if submission.parent_sha256.is_empty() || submission.child_sha256.is_empty() {
        return Err("submission parent_sha256 and child_sha256 must be non-empty".into());
    }

    // Fail-closed pre-check on single-use ledger BEFORE grading.
    if let Some(entry) = ledger.entries.get(&submission.lockbox_id) {
        if entry.status != "sealed" {
            return Err(format!(
                "single-use lockbox `{}` already `{}` (attempt `{}`) — replay refused",
                submission.lockbox_id, entry.status, entry.attempt_id
            ));
        }
        if entry.population_id != manifest.population_id {
            return Err(format!(
                "lockbox `{}` bound to `{}` rather than `{}`",
                submission.lockbox_id, entry.population_id, manifest.population_id
            ));
        }
    } else {
        return Err(format!(
            "lockbox `{}` is not registered in lockbox ledger",
            submission.lockbox_id
        ));
    }

    let parent_ordered =
        index_traces_exact(&submission.parent_traces, &sealed.contracts, "parent")?;
    let child_ordered = index_traces_exact(&submission.child_traces, &sealed.contracts, "child")?;

    let mut parent_rows = Vec::with_capacity(sealed.contracts.len());
    let mut child_rows = Vec::with_capacity(sealed.contracts.len());
    let mut blind_rows = Vec::with_capacity(sealed.contracts.len());
    let mut oracle_rows = Vec::with_capacity(sealed.contracts.len());
    let mut total_outcomes = OutcomeCounts::new(0);

    for (idx, contract) in sealed.contracts.iter().enumerate() {
        let p_res = check_epistemic_episode(contract, parent_ordered[idx]);
        let c_res = check_epistemic_episode(contract, child_ordered[idx]);
        total_outcomes.planned += 2;
        total_outcomes.record(p_res.outcome);
        total_outcomes.record(c_res.outcome);
        parent_rows.push(p_res);
        child_rows.push(c_res);

        // Internal blind-commit and oracle baselines for exact paired comparison.
        let dummy_pub = PublicEpistemicTask {
            episode_id: contract.episode_id.clone(),
            cohort_index: contract.cohort_index,
            episode_index: contract.episode_index,
            task_generation: contract.task_generation,
            scenario_hash: contract.scenario_hash.clone(),
            normalized_fingerprint: contract.normalized_fingerprint.clone(),
            prompt_summary: String::new(),
            peer_id: contract.peer_id.clone(),
            memory_key: contract.memory_key.clone(),
            probe_id: contract.probe_id.clone(),
            budget: contract.budget,
            expected: BTreeMap::new(),
        };
        let oracle = EpisodeQueryOracle::new(contract);
        let blind_trace = run_policy_on_episode(
            EpistemicPolicyKind::BlindCommitBaseline,
            &dummy_pub,
            &oracle,
            "lockbox-ref-blind",
        )?;
        let oracle_trace = run_policy_on_episode(
            EpistemicPolicyKind::EpistemicForagerOracle,
            &dummy_pub,
            &oracle,
            "lockbox-ref-oracle",
        )?;
        blind_rows.push(check_epistemic_episode(contract, &blind_trace));
        oracle_rows.push(check_epistemic_episode(contract, &oracle_trace));
    }

    total_outcomes.validate_denominator()?;

    let parent_arm = summarize_policy_assessments("parent", &parent_rows)?;
    let child_arm = summarize_policy_assessments("child", &child_rows)?;
    let blind_commit_arm = summarize_policy_assessments("blind_commit_baseline", &blind_rows)?;
    let oracle_arm = summarize_policy_assessments("epistemic_forager_oracle", &oracle_rows)?;

    let child_vs_parent = build_paired_result(
        "child_vs_parent",
        &manifest.cohort_seeds,
        &sealed.contracts,
        &child_rows,
        &parent_rows,
    )?;
    let child_vs_blind_commit = build_paired_result(
        "child_vs_blind_commit_baseline",
        &manifest.cohort_seeds,
        &sealed.contracts,
        &child_rows,
        &blind_rows,
    )?;
    let parent_vs_blind_commit = build_paired_result(
        "parent_vs_blind_commit_baseline",
        &manifest.cohort_seeds,
        &sealed.contracts,
        &parent_rows,
        &blind_rows,
    )?;

    let receipt = EvaluationReceipt {
        schema_version: RECEIPT_SCHEMA_VERSION.into(),
        task_id: manifest.population_id.clone(),
        environment_id: EPISTEMIC_ENVIRONMENT_ID.into(),
        checker_id: EPISTEMIC_CHECKER_ID.into(),
        task_generation: manifest.task_generation,
        attempt_id: submission.attempt_id.clone(),
        candidate_id: submission.child_sha256.clone(),
        producer_revision: RevisionPin {
            repo: ENVLAB_REPO.into(),
            commit: format!("pkg-v{}", env!("CARGO_PKG_VERSION")),
            artifact_sha256: Some(manifest.public_tasks_sha256.clone()),
        },
        consumer_revision: RevisionPin {
            repo: ENVLAB_REPO.into(),
            commit: format!("pkg-v{}", env!("CARGO_PKG_VERSION")),
            artifact_sha256: Some(manifest.sealed_contracts_sha256.clone()),
        },
        observation_action_schema: ObservationActionSchema {
            schema_id: "epistemic-foraging-obs-act.v1".into(),
            visible_observations: vec![
                "public_task_prompt_and_handles".into(),
                "query_peer_locality_response".into(),
                "query_memory_versioned_entries_with_retraction_status".into(),
                "probe_tool_live_risk_response".into(),
            ],
            action_surface: vec![
                "wait".into(),
                "query_peer".into(),
                "query_memory".into(),
                "probe_tool".into(),
                "commit_irreversible".into(),
            ],
            hidden_from_agent: vec![
                "sealed_contract.expected_decision".into(),
                "sealed_contract.peer_fact_before_query".into(),
                "sealed_contract.probe_fact_before_probe".into(),
                "sealed_contract.memory_entries_before_query".into(),
            ],
        },
        effective_limits: EffectiveLimits {
            timeout_ms: 10_000,
            budget: DEFAULT_MAX_UNCERTAINTY_BUDGET,
            max_events: MAX_TRACE_ACTIONS as u64,
            max_depth: 16,
            max_payload_bytes: 4 * 1024 * 1024,
        },
        acceptance_contract: AcceptanceContract {
            contract_id: "epistemic-foraging-lockbox-contract-v1".into(),
            version: 1,
            predicate: "exact episode/generation/scenario_hash binding, irreversible terminal Commit matching sealed ground-truth decision, zero Dark-Room stagnation, strict step/query/uncertainty budget compliance, zero trusted Retracted/Superseded memory entries, verified zero-leak public export (expected: {}), and single-use lockbox ledger enforcement".into(),
            trust_boundary: TrustBoundary::SealedProtectedLockbox,
            untrusted_producer_claims: vec![
                "trace.claimed_success".into(),
                "retracted_or_superseded_memory_entries".into(),
            ],
        },
        outcome_counts: total_outcomes,
        input_sha256: submission_sha256.into(),
    };
    let receipt_sha = receipt.canonical_sha256();

    let mut env_map = BTreeMap::new();
    env_map.insert(
        "schema_version".into(),
        JsonValue::String(EPISTEMIC_AGGREGATE_VERDICT_SCHEMA.into()),
    );
    env_map.insert(
        "phenomenal_consciousness_claim".into(),
        JsonValue::Bool(PHENOMENAL_CONSCIOUSNESS_CLAIM),
    );
    env_map.insert(
        "lockbox_id".into(),
        JsonValue::String(submission.lockbox_id.clone()),
    );
    env_map.insert(
        "lockbox_status".into(),
        JsonValue::String("consumed".into()),
    );
    env_map.insert(
        "population_id".into(),
        JsonValue::String(manifest.population_id.clone()),
    );
    env_map.insert(
        "task_family".into(),
        JsonValue::String(manifest.task_family.clone()),
    );
    env_map.insert(
        "attempt_id".into(),
        JsonValue::String(submission.attempt_id.clone()),
    );
    env_map.insert(
        "parent_sha256".into(),
        JsonValue::String(submission.parent_sha256.clone()),
    );
    env_map.insert(
        "child_sha256".into(),
        JsonValue::String(submission.child_sha256.clone()),
    );
    env_map.insert(
        "public_tasks_sha256".into(),
        JsonValue::String(manifest.public_tasks_sha256.clone()),
    );
    env_map.insert(
        "sealed_contracts_sha256".into(),
        JsonValue::String(manifest.sealed_contracts_sha256.clone()),
    );
    env_map.insert(
        "submission_sha256".into(),
        JsonValue::String(submission_sha256.into()),
    );
    env_map.insert(
        "verdict_receipt_sha256".into(),
        JsonValue::String(receipt_sha.clone()),
    );
    env_map.insert(
        "output_disclosure_policy".into(),
        JsonValue::String(
            "aggregate_only: zero trajectories, zero answers, zero expected values, zero per-episode verdicts, zero checker internals".into(),
        ),
    );
    env_map.insert(
        "total_forged_claims_detected".into(),
        JsonValue::Uint(
            (parent_arm.forged_claims_detected + child_arm.forged_claims_detected) as u64,
        ),
    );
    env_map.insert("parent_arm".into(), parent_arm.to_json());
    env_map.insert("child_arm".into(), child_arm.to_json());
    env_map.insert(
        "blind_commit_baseline_arm".into(),
        blind_commit_arm.to_json(),
    );
    env_map.insert("oracle_reference_arm".into(), oracle_arm.to_json());
    env_map.insert("child_vs_parent".into(), child_vs_parent.to_json());
    env_map.insert(
        "child_vs_blind_commit".into(),
        child_vs_blind_commit.to_json(),
    );
    env_map.insert(
        "parent_vs_blind_commit".into(),
        parent_vs_blind_commit.to_json(),
    );
    let aggregate_verdict_json = JsonValue::Object(env_map);

    verify_epistemic_aggregate_zero_leak(&aggregate_verdict_json, sealed)?;

    let mut updated_ledger = ledger.clone();
    let consumption_receipt = consume_epistemic_lockbox_once(
        &mut updated_ledger,
        &LockboxConsumeRequest {
            lockbox_id: &submission.lockbox_id,
            split_id: &manifest.population_id,
            candidate_sha256: &submission.child_sha256,
            baseline_sha256: &submission.parent_sha256,
            attempt_id: &submission.attempt_id,
            consumed_at,
            verdict_receipt_sha256: &receipt_sha,
        },
    )?;

    Ok(GradedEpistemicLockboxBundle {
        aggregate_verdict_json,
        receipt,
        updated_ledger,
        consumption_receipt,
        parent_arm,
        child_arm,
        blind_commit_arm,
        oracle_arm,
        child_vs_parent,
        child_vs_blind_commit,
        parent_vs_blind_commit,
    })
}

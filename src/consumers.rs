//! Two-consumer checked task-family comparison (#4):
//! ONE frozen `nontrivial_local_vs_remote` task family & ONE qualified pure-Rust checker
//! (`crate::rsi::check_rsi_episode`) exercised across TWO pinned lab consumer profiles:
//! - Profile A: `rsi-python-sim` (`rwkv_clm_adapter.sim.world.World`, `rust_parity_defer = true`,
//!   `timeout_ms = 1000`, uniform `budget = 58`, Wave E `20261122-beyond-rules-r1-val` + shared 32-scenario suite)
//! - Profile B: `rsi-live-rust-eval` (`crates/swarm-core/src/eval.rs @ 0736fdc6`, binary `0958dffb…`,
//!   `sealed_runtime_eval.py @ 7034de13`, `triton_pin`, covering both `--deterministic-eval` 1000ms
//!   population `4b` and production 120000ms population `4c`).
//!
//! Pure Rust core: zero filesystem, clock, network, randomness, or process effects.

use std::collections::{BTreeMap, BTreeSet};

use crate::json::{parse_bounded_bytes, JsonValue, ParseLimits};
use crate::receipt::{
    AcceptanceContract, EffectiveLimits, EvaluationReceipt, ObservationActionSchema, OutcomeCounts,
    OutcomeKind, RevisionPin, TrustBoundary, ENVLAB_REPO, PINNED_RSI_GENERATOR, PINNED_RSI_REPO,
    RECEIPT_SCHEMA_VERSION,
};
use crate::rsi::{
    check_rsi_episode, Condition, ReferenceOutcomes, RsiEpisodeRecord, RsiTaskOutcome,
    SealedEpisodeContract, SealedRootTaskContract, Subregime,
};
use crate::sha256::sha256_hex;
use crate::stats::{evaluate_paired_cohorts, CohortPairedSummary, PairedCounts, PairedTestResult};

pub const TWO_CONSUMER_MANIFEST_SCHEMA: &str = "environment-lab.two-consumer-manifest.v1";
pub const TWO_CONSUMER_CONTRACTS_SCHEMA: &str = "environment-lab.two-consumer-contracts.v1";
pub const PYTHON_SIM_RECEIPTS_SCHEMA: &str = "environment-lab.rsi-python-sim-receipts.v1";
pub const LIVE_RUST_RECEIPTS_SCHEMA: &str = "environment-lab.rsi-live-rust-receipts.v1";
pub const TWO_CONSUMER_COMPARISON_SCHEMA: &str = "environment-lab.two-consumer-comparison.v1";
pub const TWO_CONSUMER_RECEIPTS_BUNDLE_SCHEMA: &str = "environment-lab.two-consumer-receipts.v1";
pub const ADAPTER_TIMING_SCHEMA: &str = "environment-lab.adapter-timing-provenance.v1";

pub const PROFILE_PYTHON_SIM: &str = "rsi-python-sim";
pub const PROFILE_LIVE_RUST_EVAL: &str = "rsi-live-rust-eval";
pub const PINNED_WAVE_E_RSI_COMMIT: &str = "7034de13e8d8db01a24508e6336f1f3012225d6a";
pub const PINNED_LIVE_RUST_COMMIT: &str = "0736fdc688bba666522b8135b129aca359d468bb";
pub const PINNED_SWARM_BINARY_SHA256: &str =
    "0958dffbd539984f38b119e585b83b1b2c56fa13a4f5ce2f1e50bede58f55832";

/// Disjoint 8-state consumer row status retaining every non-normal outcome explicitly (#4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsumerRowStatus {
    Accepted,
    Rejected,
    Failed,
    TimedOut,
    Cancelled,
    Unsupported,
    Inconclusive,
    Invalid,
}

impl ConsumerRowStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Rejected => "rejected",
            Self::Failed => "failed",
            Self::TimedOut => "timed_out",
            Self::Cancelled => "cancelled",
            Self::Unsupported => "unsupported",
            Self::Inconclusive => "inconclusive",
            Self::Invalid => "invalid",
        }
    }

    pub fn to_outcome_kind(self) -> OutcomeKind {
        match self {
            Self::Accepted => OutcomeKind::Accepted,
            Self::Rejected => OutcomeKind::Rejected,
            Self::Failed => OutcomeKind::Failed,
            Self::TimedOut => OutcomeKind::TimedOut,
            Self::Cancelled => OutcomeKind::Cancelled,
            Self::Unsupported => OutcomeKind::Invalid,
            Self::Inconclusive => OutcomeKind::Unverified,
            Self::Invalid => OutcomeKind::Invalid,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConsumerOutcomeCounts {
    pub planned: usize,
    pub accepted: usize,
    pub rejected: usize,
    pub failed: usize,
    pub timed_out: usize,
    pub cancelled: usize,
    pub unsupported: usize,
    pub inconclusive: usize,
    pub invalid: usize,
}

impl ConsumerOutcomeCounts {
    pub fn new(planned: usize) -> Self {
        Self {
            planned,
            ..Self::default()
        }
    }

    pub fn record(&mut self, status: ConsumerRowStatus) {
        match status {
            ConsumerRowStatus::Accepted => self.accepted += 1,
            ConsumerRowStatus::Rejected => self.rejected += 1,
            ConsumerRowStatus::Failed => self.failed += 1,
            ConsumerRowStatus::TimedOut => self.timed_out += 1,
            ConsumerRowStatus::Cancelled => self.cancelled += 1,
            ConsumerRowStatus::Unsupported => self.unsupported += 1,
            ConsumerRowStatus::Inconclusive => self.inconclusive += 1,
            ConsumerRowStatus::Invalid => self.invalid += 1,
        }
    }

    pub fn accounted(&self) -> usize {
        self.accepted
            + self.rejected
            + self.failed
            + self.timed_out
            + self.cancelled
            + self.unsupported
            + self.inconclusive
            + self.invalid
    }

    pub fn validate_denominator(&self) -> Result<(), String> {
        let accounted = self.accounted();
        if accounted != self.planned {
            return Err(format!(
                "consumer outcome conservation mismatch: accounted {accounted} != planned {}",
                self.planned
            ));
        }
        Ok(())
    }

    pub fn to_receipt_outcome_counts(&self) -> OutcomeCounts {
        OutcomeCounts {
            planned: self.planned,
            accepted: self.accepted,
            rejected: self.rejected,
            failed: self.failed,
            timed_out: self.timed_out,
            cancelled: self.cancelled,
            invalid: self.invalid + self.unsupported,
            unverified: self.inconclusive,
            unknown: 0,
        }
    }

    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("planned".into(), JsonValue::Uint(self.planned as u64));
        map.insert("accepted".into(), JsonValue::Uint(self.accepted as u64));
        map.insert("rejected".into(), JsonValue::Uint(self.rejected as u64));
        map.insert("failed".into(), JsonValue::Uint(self.failed as u64));
        map.insert("timed_out".into(), JsonValue::Uint(self.timed_out as u64));
        map.insert("cancelled".into(), JsonValue::Uint(self.cancelled as u64));
        map.insert(
            "unsupported".into(),
            JsonValue::Uint(self.unsupported as u64),
        );
        map.insert(
            "inconclusive".into(),
            JsonValue::Uint(self.inconclusive as u64),
        );
        map.insert("invalid".into(), JsonValue::Uint(self.invalid as u64));
        JsonValue::Object(map)
    }
}

// --------------------------------------------------------------------------- Corpus Structs

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileDigestMeta {
    pub sha256: String,
    pub bytes: usize,
    pub count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidatePairMeta {
    pub baseline_id: String,
    pub baseline_model_sha256: String,
    pub baseline_bundle_sha256: String,
    pub candidate_id: String,
    pub candidate_residual_sha256: String,
    pub candidate_bundle_sha256: String,
    pub action_head_sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileASpec {
    pub profile_id: String,
    pub consumer_repo: String,
    pub consumer_commit: String,
    pub runtime_surface: String,
    pub rust_parity_defer: bool,
    pub peer_driver: String,
    pub clock_model: String,
    pub timeout_ms: u64,
    pub budget_policy: String,
    pub val_run_id: String,
    pub val_plan_sha256: String,
    pub val_cohort_seeds: Vec<u64>,
    pub upstream_worker_seconds_ms: u64,
    pub upstream_wall_max_host_ms: u64,
    pub upstream_hosts: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileBSpec {
    pub profile_id: String,
    pub consumer_repo: String,
    pub consumer_commit: String,
    pub orchestrator_commit: String,
    pub runtime_surface: String,
    pub swarm_binary_sha256: String,
    pub triton_pin_manifest_sha256: String,
    pub triton_pin_misses: u64,
    pub triton_pin_rewritten: u64,
    pub peer_driver: String,
    pub clock_model: String,
    pub budget_policy: String,
    pub aa_noise_floor_run_id: String,
    pub aa_noise_floor_plan_sha256: String,
    pub aa_discordant_pairs: u64,
    pub aa_total_pairs: u64,
    pub det_run_id: String,
    pub det_plan_sha256: String,
    pub det_timeout_ms: u64,
    pub prod_run_id: String,
    pub prod_plan_sha256: String,
    pub prod_timeout_ms: u64,
    pub upstream_host: String,
    pub upstream_gpu: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TwoConsumerManifest {
    pub corpus_id: String,
    pub task_family: String,
    pub generator_version: String,
    pub task_generation: u32,
    pub producer_repo: String,
    pub producer_commit: String,
    pub total_contracts: usize,
    pub effective_limits: EffectiveLimits,
    pub candidate_pair: CandidatePairMeta,
    pub profile_a: ProfileASpec,
    pub profile_b: ProfileBSpec,
    pub files: BTreeMap<String, FileDigestMeta>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrozenFamilyContract {
    pub population_slice: String,
    pub scenario_id: String,
    pub cohort_index: usize,
    pub cohort_seed: u64,
    pub episode_index: usize,
    pub seed: u64,
    pub subregime: Subregime,
    pub task_generation: u32,
    pub scenario_hash: String,
    pub runtime_scenario_hash: Option<String>,
    pub normalized_parent: String,
    pub timeout_ms: u64,
    pub budget: u64,
    pub max_events: u64,
    pub s0_latency_ms: u64,
    pub root_tasks: Vec<SealedRootTaskContract>,
}

impl FrozenFamilyContract {
    pub fn to_sealed_contract(
        &self,
        effective_timeout_ms: u64,
        effective_budget: u64,
    ) -> SealedEpisodeContract {
        SealedEpisodeContract {
            scenario_id: self.scenario_id.clone(),
            cohort_index: self.cohort_index,
            cohort_seed: self.cohort_seed,
            episode_index: self.episode_index,
            seed: self.seed,
            subregime: self.subregime,
            task_generation: self.task_generation,
            scenario_hash: self.scenario_hash.clone(),
            normalized_parent: self.normalized_parent.clone(),
            timeout_ms: effective_timeout_ms,
            budget: effective_budget,
            max_events: self.max_events,
            root_tasks: self.root_tasks.clone(),
            reference_outcomes: ReferenceOutcomes {
                rules_multi: false,
                rules_solo: false,
                always_prefer_request_multi: false,
                always_prefer_request_solo: false,
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrozenFamilyContractsStore {
    pub corpus_id: String,
    pub task_family: String,
    pub producer_repo: String,
    pub producer_commit: String,
    pub generator_version: String,
    pub task_generation: u32,
    pub contracts: Vec<FrozenFamilyContract>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PythonSimReceipt {
    pub population_slice: String,
    pub arm: String,
    pub candidate_id: String,
    pub uid: String,
    pub scenario_id: String,
    pub cohort_index: usize,
    pub episode_index: usize,
    pub condition: Condition,
    pub comm_mode: String,
    pub rust_parity_defer: bool,
    pub subregime: Subregime,
    pub seed: u64,
    pub task_generation: u32,
    pub scenario_hash: String,
    pub normalized_parent: String,
    pub all_correct: bool,
    pub time_ms: u64,
    pub budget: u64,
    pub budget_used: u64,
    pub budget_exhausted: bool,
    pub event_cap_hit: bool,
    pub timed_out: bool,
    pub events_ingested: u64,
    pub steps: u64,
    pub messages: u64,
    pub bytes: u64,
    pub backend_calls: u64,
    pub root_task_id: String,
    pub assignee: String,
    pub answer: Option<String>,
    pub answer_witness_present: bool,
    pub completions: u64,
    pub cancelled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PythonSimReceiptBundle {
    pub profile_id: String,
    pub run_id: String,
    pub plan_sha256: String,
    pub consumer_repo: String,
    pub consumer_commit: String,
    pub attempt_id: String,
    pub rust_parity_defer: bool,
    pub timeout_ms: u64,
    pub budget: u64,
    pub receipts: Vec<PythonSimReceipt>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveRustReceipt {
    pub population_slice: String,
    pub arm: String,
    pub candidate_id: String,
    pub episode: String,
    pub cohort_index: usize,
    pub episode_index: usize,
    pub subregime: Subregime,
    pub seed: u64,
    pub task_generation: u32,
    pub episode_hash: String,
    pub frozen_scenario_hash: String,
    pub normalized_parent: String,
    pub condition: String,
    pub transport: String,
    pub backend: String,
    pub comm_policy: String,
    pub deterministic_eval: bool,
    pub runtime_timeout_ms: u64,
    pub success: bool,
    pub tasks: u64,
    pub tasks_correct: u64,
    pub timed_out: bool,
    pub elapsed_ms: u64,
    pub budget: Option<u64>,
    pub budget_used: u64,
    pub budget_exhausted: bool,
    pub events_ingested: u64,
    pub messages: u64,
    pub bytes: u64,
    pub backend_calls: u64,
    pub backend_time_us: u64,
    pub ingest_calls: u64,
    pub ingest_time_us: u64,
    pub decision_us_p50: u64,
    pub invalid_actions: u64,
    pub request_timeouts: u64,
    pub error: Option<String>,
    pub request_information_decisions: u64,
    pub root_task_id: String,
    pub assignee: String,
    pub trace_witness_present: bool,
    pub trace_answer: Option<String>,
    pub trace_status: Option<String>,
    pub trace_completions: u64,
    pub trace_cancelled: bool,
    pub trace_last_t_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveRustReceiptBundle {
    pub profile_id: String,
    pub mode: String,
    pub run_id: String,
    pub plan_sha256: String,
    pub consumer_repo: String,
    pub consumer_commit: String,
    pub orchestrator_commit: String,
    pub swarm_binary_sha256: String,
    pub triton_pin_manifest_sha256: String,
    pub triton_pin_misses: u64,
    pub triton_pin_rewritten: u64,
    pub attempt_id: String,
    pub timeout_ms: u64,
    pub receipts: Vec<LiveRustReceipt>,
}

// --------------------------------------------------------------------------- Checked Row & Reports

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsumerCheckedRow {
    pub profile_id: String,
    pub population_slice: String,
    pub arm: String,
    pub candidate_id: String,
    pub attempt_id: String,
    pub scenario_id: String,
    pub cohort_index: usize,
    pub episode_index: usize,
    pub condition: Condition,
    pub subregime: Subregime,
    pub scenario_hash: String,
    pub runtime_scenario_hash: Option<String>,
    pub normalized_parent: String,
    pub claimed_success: bool,
    pub status: ConsumerRowStatus,
    pub checker_accepted: bool,
    pub claim_disagreement: bool,
    pub forged_success_detected: bool,
    pub reason: Option<String>,
    pub timeout_override_detected: bool,
    pub time_ms: u64,
    pub budget_limit: Option<u64>,
    pub budget_used: u64,
    pub events_ingested: u64,
    pub messages: u64,
    pub request_information_decisions: Option<u64>,
}

impl ConsumerCheckedRow {
    pub fn to_disagreement_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "profile_id".into(),
            JsonValue::String(self.profile_id.clone()),
        );
        map.insert(
            "population_slice".into(),
            JsonValue::String(self.population_slice.clone()),
        );
        map.insert("arm".into(), JsonValue::String(self.arm.clone()));
        map.insert(
            "candidate_id".into(),
            JsonValue::String(self.candidate_id.clone()),
        );
        map.insert(
            "scenario_id".into(),
            JsonValue::String(self.scenario_id.clone()),
        );
        map.insert(
            "condition".into(),
            JsonValue::String(self.condition.as_str().into()),
        );
        map.insert(
            "subregime".into(),
            JsonValue::String(self.subregime.as_str().into()),
        );
        map.insert(
            "claimed_success".into(),
            JsonValue::Bool(self.claimed_success),
        );
        map.insert(
            "checker_status".into(),
            JsonValue::String(self.status.as_str().into()),
        );
        map.insert(
            "reason".into(),
            match &self.reason {
                Some(r) => JsonValue::String(r.clone()),
                None => JsonValue::Null,
            },
        );
        map.insert(
            "budget_limit".into(),
            match self.budget_limit {
                Some(b) => JsonValue::Uint(b),
                None => JsonValue::Null,
            },
        );
        map.insert("budget_used".into(), JsonValue::Uint(self.budget_used));
        map.insert("time_ms".into(), JsonValue::Uint(self.time_ms));
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProfileArmConditionSummary {
    pub profile_id: String,
    pub population_slice: String,
    pub arm: String,
    pub candidate_id: String,
    pub condition: Condition,
    pub counts: ConsumerOutcomeCounts,
    pub producer_claimed_success: usize,
    pub claim_disagreements: usize,
    pub forged_success_detected: usize,
    pub remote_needed_accepted: usize,
    pub remote_needed_planned: usize,
    pub local_needed_accepted: usize,
    pub local_needed_planned: usize,
    pub mean_time_ms: f64,
    pub min_time_ms: u64,
    pub max_time_ms: u64,
    pub remote_needed_with_request_info: Option<usize>,
    pub strict_1000ms_timeout_exceedances: usize,
    pub receipt_sha256: String,
}

impl ProfileArmConditionSummary {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "profile_id".into(),
            JsonValue::String(self.profile_id.clone()),
        );
        map.insert(
            "population_slice".into(),
            JsonValue::String(self.population_slice.clone()),
        );
        map.insert("arm".into(), JsonValue::String(self.arm.clone()));
        map.insert(
            "candidate_id".into(),
            JsonValue::String(self.candidate_id.clone()),
        );
        map.insert(
            "condition".into(),
            JsonValue::String(self.condition.as_str().into()),
        );
        map.insert("outcomes".into(), self.counts.to_json());
        map.insert(
            "producer_claimed_success".into(),
            JsonValue::Uint(self.producer_claimed_success as u64),
        );
        map.insert(
            "claim_disagreements".into(),
            JsonValue::Uint(self.claim_disagreements as u64),
        );
        map.insert(
            "forged_success_detected".into(),
            JsonValue::Uint(self.forged_success_detected as u64),
        );
        map.insert(
            "remote_needed_accepted".into(),
            JsonValue::Uint(self.remote_needed_accepted as u64),
        );
        map.insert(
            "remote_needed_planned".into(),
            JsonValue::Uint(self.remote_needed_planned as u64),
        );
        map.insert(
            "local_needed_accepted".into(),
            JsonValue::Uint(self.local_needed_accepted as u64),
        );
        map.insert(
            "local_needed_planned".into(),
            JsonValue::Uint(self.local_needed_planned as u64),
        );
        map.insert("mean_time_ms".into(), JsonValue::Float(self.mean_time_ms));
        map.insert("min_time_ms".into(), JsonValue::Uint(self.min_time_ms));
        map.insert("max_time_ms".into(), JsonValue::Uint(self.max_time_ms));
        map.insert(
            "remote_needed_with_request_info".into(),
            match self.remote_needed_with_request_info {
                Some(v) => JsonValue::Uint(v as u64),
                None => JsonValue::Null,
            },
        );
        map.insert(
            "strict_1000ms_timeout_exceedances".into(),
            JsonValue::Uint(self.strict_1000ms_timeout_exceedances as u64),
        );
        map.insert(
            "receipt_sha256".into(),
            JsonValue::String(self.receipt_sha256.clone()),
        );
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoundaryControlResult {
    pub id: String,
    pub profile_id: String,
    pub expected_status: ConsumerRowStatus,
    pub observed_status: ConsumerRowStatus,
    pub passed: bool,
    pub detail: String,
}

impl BoundaryControlResult {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("id".into(), JsonValue::String(self.id.clone()));
        map.insert(
            "profile_id".into(),
            JsonValue::String(self.profile_id.clone()),
        );
        map.insert(
            "expected_status".into(),
            JsonValue::String(self.expected_status.as_str().into()),
        );
        map.insert(
            "observed_status".into(),
            JsonValue::String(self.observed_status.as_str().into()),
        );
        map.insert("passed".into(), JsonValue::Bool(self.passed));
        map.insert("detail".into(), JsonValue::String(self.detail.clone()));
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedSuiteCrossCheck {
    pub shared_scenarios: usize,
    pub exact_scenario_id_matches: usize,
    pub exact_frozen_hash_matches: usize,
    pub exact_normalized_parent_matches: usize,
    pub runtime_timeout_hash_overrides_in_4c: usize,
    pub python_sim_rules_multi_accepted: usize,
    pub python_sim_rules_solo_accepted: usize,
    pub python_sim_apr_multi_accepted: usize,
    pub python_sim_apr_solo_accepted: usize,
    pub python_sim_multi_time_ms_min: u64,
    pub python_sim_multi_time_ms_max: u64,
    pub live_rust_4b_multi_time_ms_min: u64,
    pub live_rust_4b_multi_time_ms_max: u64,
    pub live_rust_4c_multi_time_ms_min: u64,
    pub live_rust_4c_multi_time_ms_max: u64,
}

impl SharedSuiteCrossCheck {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "shared_scenarios".into(),
            JsonValue::Uint(self.shared_scenarios as u64),
        );
        map.insert(
            "exact_scenario_id_matches".into(),
            JsonValue::Uint(self.exact_scenario_id_matches as u64),
        );
        map.insert(
            "exact_frozen_hash_matches".into(),
            JsonValue::Uint(self.exact_frozen_hash_matches as u64),
        );
        map.insert(
            "exact_normalized_parent_matches".into(),
            JsonValue::Uint(self.exact_normalized_parent_matches as u64),
        );
        map.insert(
            "runtime_timeout_hash_overrides_in_4c".into(),
            JsonValue::Uint(self.runtime_timeout_hash_overrides_in_4c as u64),
        );
        map.insert(
            "python_sim_rules_multi_accepted".into(),
            JsonValue::Uint(self.python_sim_rules_multi_accepted as u64),
        );
        map.insert(
            "python_sim_rules_solo_accepted".into(),
            JsonValue::Uint(self.python_sim_rules_solo_accepted as u64),
        );
        map.insert(
            "python_sim_apr_multi_accepted".into(),
            JsonValue::Uint(self.python_sim_apr_multi_accepted as u64),
        );
        map.insert(
            "python_sim_apr_solo_accepted".into(),
            JsonValue::Uint(self.python_sim_apr_solo_accepted as u64),
        );
        map.insert(
            "python_sim_multi_time_ms_min".into(),
            JsonValue::Uint(self.python_sim_multi_time_ms_min),
        );
        map.insert(
            "python_sim_multi_time_ms_max".into(),
            JsonValue::Uint(self.python_sim_multi_time_ms_max),
        );
        map.insert(
            "live_rust_4b_multi_time_ms_min".into(),
            JsonValue::Uint(self.live_rust_4b_multi_time_ms_min),
        );
        map.insert(
            "live_rust_4b_multi_time_ms_max".into(),
            JsonValue::Uint(self.live_rust_4b_multi_time_ms_max),
        );
        map.insert(
            "live_rust_4c_multi_time_ms_min".into(),
            JsonValue::Uint(self.live_rust_4c_multi_time_ms_min),
        );
        map.insert(
            "live_rust_4c_multi_time_ms_max".into(),
            JsonValue::Uint(self.live_rust_4c_multi_time_ms_max),
        );
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReuseDimension {
    pub dimension: String,
    pub classification: String,
    pub profile_a_behavior: String,
    pub profile_b_behavior: String,
    pub boundary_decision: String,
}

impl ReuseDimension {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "dimension".into(),
            JsonValue::String(self.dimension.clone()),
        );
        map.insert(
            "classification".into(),
            JsonValue::String(self.classification.clone()),
        );
        map.insert(
            "profile_a_behavior".into(),
            JsonValue::String(self.profile_a_behavior.clone()),
        );
        map.insert(
            "profile_b_behavior".into(),
            JsonValue::String(self.profile_b_behavior.clone()),
        );
        map.insert(
            "boundary_decision".into(),
            JsonValue::String(self.boundary_decision.clone()),
        );
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReuseBoundaryAssessment {
    pub extract_shared_adapter_package: bool,
    pub shared_product_neutral_core: Vec<String>,
    pub local_adapter_responsibilities: BTreeMap<String, Vec<String>>,
    pub dimensions: Vec<ReuseDimension>,
}

impl ReuseBoundaryAssessment {
    pub fn to_json(&self) -> JsonValue {
        let str_arr =
            |xs: &[String]| JsonValue::Array(xs.iter().cloned().map(JsonValue::String).collect());
        let mut local_map = BTreeMap::new();
        for (k, v) in &self.local_adapter_responsibilities {
            local_map.insert(k.clone(), str_arr(v));
        }
        let mut map = BTreeMap::new();
        map.insert(
            "extract_shared_adapter_package".into(),
            JsonValue::Bool(self.extract_shared_adapter_package),
        );
        map.insert(
            "shared_product_neutral_core".into(),
            str_arr(&self.shared_product_neutral_core),
        );
        map.insert(
            "local_adapter_responsibilities".into(),
            JsonValue::Object(local_map),
        );
        map.insert(
            "dimensions".into(),
            JsonValue::Array(
                self.dimensions
                    .iter()
                    .map(ReuseDimension::to_json)
                    .collect(),
            ),
        );
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdapterWorkUnits {
    pub profile_id: String,
    pub receipts_mapped: usize,
    pub contracts_checked: usize,
    pub input_bytes_parsed: usize,
    pub witness_lookups: usize,
}

impl AdapterWorkUnits {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "profile_id".into(),
            JsonValue::String(self.profile_id.clone()),
        );
        map.insert(
            "receipts_mapped".into(),
            JsonValue::Uint(self.receipts_mapped as u64),
        );
        map.insert(
            "contracts_checked".into(),
            JsonValue::Uint(self.contracts_checked as u64),
        );
        map.insert(
            "input_bytes_parsed".into(),
            JsonValue::Uint(self.input_bytes_parsed as u64),
        );
        map.insert(
            "witness_lookups".into(),
            JsonValue::Uint(self.witness_lookups as u64),
        );
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TwoConsumerComparisonReport {
    pub passed: bool,
    pub corpus_id: String,
    pub task_family: String,
    pub producer_repo: String,
    pub producer_commit: String,
    pub generator_version: String,
    pub total_contracts: usize,
    pub total_executed_receipts: usize,
    pub profile_a_summaries: Vec<ProfileArmConditionSummary>,
    pub profile_b_det_summaries: Vec<ProfileArmConditionSummary>,
    pub profile_b_prod_summaries: Vec<ProfileArmConditionSummary>,
    pub paired_comparisons: Vec<PairedTestResult>,
    pub claim_disagreements: Vec<ConsumerCheckedRow>,
    pub shared_suite_cross_check: SharedSuiteCrossCheck,
    pub boundary_controls: Vec<BoundaryControlResult>,
    pub boundary_outcome_totals: ConsumerOutcomeCounts,
    pub reuse_assessment: ReuseBoundaryAssessment,
    pub adapter_work_units: Vec<AdapterWorkUnits>,
    pub receipts: Vec<EvaluationReceipt>,
    pub receipts_round_trip_verified: bool,
    pub prod_4c_mean_multi_latency_delta_ms: f64,
    pub prod_4c_mean_multi_latency_delta_pct: f64,
}

impl TwoConsumerComparisonReport {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "schema_version".into(),
            JsonValue::String(TWO_CONSUMER_COMPARISON_SCHEMA.into()),
        );
        map.insert("passed".into(), JsonValue::Bool(self.passed));
        map.insert(
            "corpus_id".into(),
            JsonValue::String(self.corpus_id.clone()),
        );
        map.insert(
            "task_family".into(),
            JsonValue::String(self.task_family.clone()),
        );
        map.insert(
            "producer_repo".into(),
            JsonValue::String(self.producer_repo.clone()),
        );
        map.insert(
            "producer_commit".into(),
            JsonValue::String(self.producer_commit.clone()),
        );
        map.insert(
            "generator_version".into(),
            JsonValue::String(self.generator_version.clone()),
        );
        map.insert(
            "total_contracts".into(),
            JsonValue::Uint(self.total_contracts as u64),
        );
        map.insert(
            "total_executed_receipts".into(),
            JsonValue::Uint(self.total_executed_receipts as u64),
        );
        map.insert(
            "profile_a_python_sim".into(),
            JsonValue::Array(
                self.profile_a_summaries
                    .iter()
                    .map(ProfileArmConditionSummary::to_json)
                    .collect(),
            ),
        );
        map.insert(
            "profile_b_live_rust_det".into(),
            JsonValue::Array(
                self.profile_b_det_summaries
                    .iter()
                    .map(ProfileArmConditionSummary::to_json)
                    .collect(),
            ),
        );
        map.insert(
            "profile_b_live_rust_prod".into(),
            JsonValue::Array(
                self.profile_b_prod_summaries
                    .iter()
                    .map(ProfileArmConditionSummary::to_json)
                    .collect(),
            ),
        );
        map.insert(
            "paired_comparisons".into(),
            JsonValue::Array(
                self.paired_comparisons
                    .iter()
                    .map(PairedTestResult::to_json)
                    .collect(),
            ),
        );
        map.insert(
            "claim_disagreements".into(),
            JsonValue::Array(
                self.claim_disagreements
                    .iter()
                    .map(ConsumerCheckedRow::to_disagreement_json)
                    .collect(),
            ),
        );
        map.insert(
            "shared_suite_cross_check".into(),
            self.shared_suite_cross_check.to_json(),
        );
        map.insert(
            "boundary_controls".into(),
            JsonValue::Array(
                self.boundary_controls
                    .iter()
                    .map(BoundaryControlResult::to_json)
                    .collect(),
            ),
        );
        map.insert(
            "boundary_outcome_totals".into(),
            self.boundary_outcome_totals.to_json(),
        );
        map.insert(
            "reuse_boundary_assessment".into(),
            self.reuse_assessment.to_json(),
        );
        map.insert(
            "adapter_work_units".into(),
            JsonValue::Array(
                self.adapter_work_units
                    .iter()
                    .map(AdapterWorkUnits::to_json)
                    .collect(),
            ),
        );
        map.insert(
            "receipts_count".into(),
            JsonValue::Uint(self.receipts.len() as u64),
        );
        map.insert(
            "receipts_round_trip_verified".into(),
            JsonValue::Bool(self.receipts_round_trip_verified),
        );
        map.insert(
            "prod_4c_mean_multi_latency_delta_ms".into(),
            JsonValue::Float(self.prod_4c_mean_multi_latency_delta_ms),
        );
        map.insert(
            "prod_4c_mean_multi_latency_delta_pct".into(),
            JsonValue::Float(self.prod_4c_mean_multi_latency_delta_pct),
        );
        JsonValue::Object(map)
    }

    pub fn receipts_bundle_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "schema_version".into(),
            JsonValue::String(TWO_CONSUMER_RECEIPTS_BUNDLE_SCHEMA.into()),
        );
        map.insert(
            "corpus_id".into(),
            JsonValue::String(self.corpus_id.clone()),
        );
        map.insert(
            "receipt_schema_version".into(),
            JsonValue::String(RECEIPT_SCHEMA_VERSION.into()),
        );
        map.insert(
            "round_trip_verified".into(),
            JsonValue::Bool(self.receipts_round_trip_verified),
        );
        map.insert(
            "receipts".into(),
            JsonValue::Array(
                self.receipts
                    .iter()
                    .map(EvaluationReceipt::to_json)
                    .collect(),
            ),
        );
        JsonValue::Object(map)
    }
}

// --------------------------------------------------------------------------- Local Profile Adapters

/// Local Profile A adapter (`rsi-python-sim` / `World`): maps a Python-sim receipt
/// onto Environment Lab's single qualified pure-Rust checker (`check_rsi_episode`),
/// retaining unsupported and inconclusive rows explicitly.
pub fn adapt_and_check_python_sim_row(
    contract: &FrozenFamilyContract,
    receipt: &PythonSimReceipt,
    attempt_id: &str,
) -> ConsumerCheckedRow {
    let make_row = |status: ConsumerRowStatus,
                    claimed: bool,
                    forged: bool,
                    disagree: bool,
                    reason: Option<String>| ConsumerCheckedRow {
        profile_id: PROFILE_PYTHON_SIM.into(),
        population_slice: contract.population_slice.clone(),
        arm: receipt.arm.clone(),
        candidate_id: receipt.candidate_id.clone(),
        attempt_id: attempt_id.into(),
        scenario_id: contract.scenario_id.clone(),
        cohort_index: contract.cohort_index,
        episode_index: contract.episode_index,
        condition: receipt.condition,
        subregime: contract.subregime,
        scenario_hash: contract.scenario_hash.clone(),
        runtime_scenario_hash: contract.runtime_scenario_hash.clone(),
        normalized_parent: contract.normalized_parent.clone(),
        claimed_success: claimed,
        status,
        checker_accepted: status == ConsumerRowStatus::Accepted,
        claim_disagreement: disagree,
        forged_success_detected: forged,
        reason,
        timeout_override_detected: false,
        time_ms: receipt.time_ms,
        budget_limit: Some(receipt.budget),
        budget_used: receipt.budget_used,
        events_ingested: receipt.events_ingested,
        messages: receipt.messages,
        request_information_decisions: None,
    };

    // Profile A specific compatibility checks
    let expected_comm = match receipt.condition {
        Condition::Multi => "rules",
        Condition::Solo => "disabled",
    };
    if !receipt.rust_parity_defer
        || receipt.comm_mode != expected_comm
        || receipt.budget != contract.budget
    {
        return make_row(
            ConsumerRowStatus::Unsupported,
            receipt.all_correct,
            false,
            receipt.all_correct,
            Some("unsupported_python_sim_profile_config".into()),
        );
    }

    // Missing World answer witness on a claimed-success receipt is Inconclusive (never coerced to Accepted).
    if !receipt.answer_witness_present && receipt.all_correct {
        return make_row(
            ConsumerRowStatus::Inconclusive,
            true,
            false,
            true,
            Some("missing_world_answer_witness".into()),
        );
    }

    let sealed = contract.to_sealed_contract(contract.timeout_ms, contract.budget);
    let record = RsiEpisodeRecord {
        scenario_id: receipt.scenario_id.clone(),
        cohort_index: receipt.cohort_index,
        episode_index: receipt.episode_index,
        condition: receipt.condition,
        seed: receipt.seed,
        task_generation: receipt.task_generation,
        attempt_id: attempt_id.into(),
        scenario_hash: receipt.scenario_hash.clone(),
        normalized_parent: receipt.normalized_parent.clone(),
        claimed_all_correct: receipt.all_correct,
        time_ms: receipt.time_ms,
        budget_used: receipt.budget_used,
        budget_exhausted: receipt.budget_exhausted,
        event_cap_hit: receipt.event_cap_hit,
        timed_out: receipt.timed_out,
        events_ingested: receipt.events_ingested,
        steps: receipt.steps,
        messages: receipt.messages,
        bytes: receipt.bytes,
        tasks: vec![RsiTaskOutcome {
            id: receipt.root_task_id.clone(),
            assignee: receipt.assignee.clone(),
            answer: receipt.answer.clone(),
            completions: receipt.completions,
            cancelled: receipt.cancelled,
        }],
    };
    let assessment = check_rsi_episode(&sealed, attempt_id, receipt.condition, &record);
    let status = match assessment.outcome {
        OutcomeKind::Accepted => ConsumerRowStatus::Accepted,
        OutcomeKind::Rejected => ConsumerRowStatus::Rejected,
        OutcomeKind::Failed => ConsumerRowStatus::Failed,
        OutcomeKind::TimedOut => ConsumerRowStatus::TimedOut,
        OutcomeKind::Cancelled => ConsumerRowStatus::Cancelled,
        OutcomeKind::Invalid => ConsumerRowStatus::Invalid,
        OutcomeKind::Unverified | OutcomeKind::Unknown => ConsumerRowStatus::Inconclusive,
    };
    make_row(
        status,
        receipt.all_correct,
        assessment.forged_success_detected,
        assessment.claim_disagreement,
        assessment.reason.map(|r| r.as_str().to_string()),
    )
}

/// Local Profile B adapter (`rsi-live-rust-eval` / `eval.rs` + `sealed_runtime_eval.py`):
/// maps a Live-Rust `eval.jsonl` + `local-trace.jsonl` receipt onto Environment Lab's
/// single qualified pure-Rust checker (`check_rsi_episode`).
pub fn adapt_and_check_live_rust_row(
    contract: &FrozenFamilyContract,
    receipt: &LiveRustReceipt,
    attempt_id: &str,
    enforce_frozen_timeout: bool,
) -> ConsumerCheckedRow {
    let mapped_condition = match receipt.condition.as_str() {
        "multi-comm" => Some(Condition::Multi),
        "single-agent" => Some(Condition::Solo),
        _ => None,
    };
    let timeout_override_detected = receipt.runtime_timeout_ms != contract.timeout_ms;

    let make_row = |cond: Condition,
                    status: ConsumerRowStatus,
                    forged: bool,
                    disagree: bool,
                    reason: Option<String>| ConsumerCheckedRow {
        profile_id: PROFILE_LIVE_RUST_EVAL.into(),
        population_slice: contract.population_slice.clone(),
        arm: receipt.arm.clone(),
        candidate_id: receipt.candidate_id.clone(),
        attempt_id: attempt_id.into(),
        scenario_id: contract.scenario_id.clone(),
        cohort_index: contract.cohort_index,
        episode_index: contract.episode_index,
        condition: cond,
        subregime: contract.subregime,
        scenario_hash: contract.scenario_hash.clone(),
        runtime_scenario_hash: Some(receipt.episode_hash.clone()),
        normalized_parent: contract.normalized_parent.clone(),
        claimed_success: receipt.success,
        status,
        checker_accepted: status == ConsumerRowStatus::Accepted,
        claim_disagreement: disagree,
        forged_success_detected: forged,
        reason,
        timeout_override_detected,
        time_ms: receipt.elapsed_ms,
        budget_limit: receipt.budget,
        budget_used: receipt.budget_used,
        events_ingested: receipt.events_ingested,
        messages: receipt.messages,
        request_information_decisions: Some(receipt.request_information_decisions),
    };

    // Profile B specific unsupported checks (matches crates/swarm-core/src/eval.rs:722)
    let Some(cond) = mapped_condition else {
        return make_row(
            Condition::Multi,
            ConsumerRowStatus::Unsupported,
            false,
            receipt.success,
            Some("unsupported_live_rust_condition".into()),
        );
    };
    if receipt.deterministic_eval && receipt.transport != "local-process" {
        return make_row(
            cond,
            ConsumerRowStatus::Unsupported,
            false,
            receipt.success,
            Some("unsupported_deterministic_eval_transport".into()),
        );
    }
    if receipt.backend != "hybrid" {
        return make_row(
            cond,
            ConsumerRowStatus::Unsupported,
            false,
            receipt.success,
            Some("unsupported_live_rust_backend".into()),
        );
    }

    // Identity check on eval.jsonl.identity.json hash binding (explicitly tracking 4c timeout-override hash)
    let expected_runtime_hash = if timeout_override_detected {
        contract
            .runtime_scenario_hash
            .as_deref()
            .unwrap_or(contract.scenario_hash.as_str())
    } else {
        contract.scenario_hash.as_str()
    };
    if receipt.episode_hash != expected_runtime_hash
        || receipt.frozen_scenario_hash != contract.scenario_hash
    {
        return make_row(
            cond,
            ConsumerRowStatus::Invalid,
            receipt.success,
            receipt.success,
            Some("crossed_live_rust_episode_hash".into()),
        );
    }

    // Missing trace answer witness on a claimed-success receipt is Inconclusive (never coerced to Accepted).
    if !receipt.trace_witness_present && receipt.success {
        return make_row(
            cond,
            ConsumerRowStatus::Inconclusive,
            false,
            true,
            Some("missing_live_rust_trace_witness".into()),
        );
    }

    if receipt.error.is_some() {
        let status = if receipt.success {
            ConsumerRowStatus::Rejected
        } else {
            ConsumerRowStatus::Failed
        };
        return make_row(
            cond,
            status,
            receipt.success,
            receipt.success,
            Some("live_rust_runtime_error".into()),
        );
    }

    // Profile B budget semantics: multi-comm has budget = null (unbounded in eval.rs),
    // single-agent sets budget = multi.budget_used; budget_exhausted is always enforced strictly!
    let effective_budget = match (cond, receipt.budget) {
        (Condition::Multi, None) => u64::MAX,
        (_, Some(b)) => b,
        (Condition::Solo, None) => contract.budget,
    };
    let effective_timeout_ms = if enforce_frozen_timeout {
        contract.timeout_ms
    } else {
        receipt.runtime_timeout_ms
    };

    let sealed = contract.to_sealed_contract(effective_timeout_ms, effective_budget);
    let record = RsiEpisodeRecord {
        scenario_id: receipt.episode.clone(),
        cohort_index: receipt.cohort_index,
        episode_index: receipt.episode_index,
        condition: cond,
        seed: receipt.seed,
        task_generation: receipt.task_generation,
        attempt_id: attempt_id.into(),
        scenario_hash: contract.scenario_hash.clone(),
        normalized_parent: receipt.normalized_parent.clone(),
        claimed_all_correct: receipt.success,
        time_ms: receipt.elapsed_ms,
        budget_used: receipt.budget_used,
        budget_exhausted: receipt.budget_exhausted,
        event_cap_hit: false,
        timed_out: receipt.timed_out,
        events_ingested: receipt.events_ingested,
        steps: receipt.backend_calls,
        messages: receipt.messages,
        bytes: receipt.bytes,
        tasks: vec![RsiTaskOutcome {
            id: receipt.root_task_id.clone(),
            assignee: receipt.assignee.clone(),
            answer: receipt.trace_answer.clone(),
            completions: receipt.trace_completions,
            cancelled: receipt.trace_cancelled,
        }],
    };
    let assessment = check_rsi_episode(&sealed, attempt_id, cond, &record);
    let status = match assessment.outcome {
        OutcomeKind::Accepted => ConsumerRowStatus::Accepted,
        OutcomeKind::Rejected => ConsumerRowStatus::Rejected,
        OutcomeKind::Failed => ConsumerRowStatus::Failed,
        OutcomeKind::TimedOut => ConsumerRowStatus::TimedOut,
        OutcomeKind::Cancelled => ConsumerRowStatus::Cancelled,
        OutcomeKind::Invalid => ConsumerRowStatus::Invalid,
        OutcomeKind::Unverified | OutcomeKind::Unknown => ConsumerRowStatus::Inconclusive,
    };
    make_row(
        cond,
        status,
        assessment.forged_success_detected,
        assessment.claim_disagreement,
        assessment.reason.map(|r| r.as_str().to_string()),
    )
}

// --------------------------------------------------------------------------- Full Comparison Engine

pub fn verify_corpus_digests(
    manifest: &TwoConsumerManifest,
    contracts_bytes: &[u8],
    py_val_bytes: &[u8],
    py_shared_bytes: &[u8],
    det_bytes: &[u8],
    prod_bytes: &[u8],
) -> Result<(), String> {
    let pairs = [
        ("task_contracts.json", contracts_bytes),
        ("python_sim_receipts.json", py_val_bytes),
        ("python_sim_shared_suite_receipts.json", py_shared_bytes),
        ("live_rust_det_receipts.json", det_bytes),
        ("live_rust_prod_receipts.json", prod_bytes),
    ];
    for (name, raw) in pairs {
        let meta = manifest
            .files
            .get(name)
            .ok_or_else(|| format!("manifest missing file digest entry `{name}`"))?;
        let actual_sha = sha256_hex(raw);
        if actual_sha != meta.sha256 {
            return Err(format!(
                "corpus digest mismatch for `{name}`: actual {actual_sha} != manifest {}",
                meta.sha256
            ));
        }
        if raw.len() != meta.bytes {
            return Err(format!(
                "corpus byte length mismatch for `{name}`: actual {} != manifest {}",
                raw.len(),
                meta.bytes
            ));
        }
    }
    Ok(())
}

fn summarize_rows(
    rows: &[ConsumerCheckedRow],
    receipt: &EvaluationReceipt,
    count_request_info: bool,
) -> Result<ProfileArmConditionSummary, String> {
    let first = rows
        .first()
        .ok_or("cannot summarize empty consumer row slice")?;
    let mut counts = ConsumerOutcomeCounts::new(rows.len());
    let mut producer_claimed_success = 0usize;
    let mut claim_disagreements = 0usize;
    let mut forged_success_detected = 0usize;
    let mut remote_needed_accepted = 0usize;
    let mut remote_needed_planned = 0usize;
    let mut local_needed_accepted = 0usize;
    let mut local_needed_planned = 0usize;
    let mut time_sum: u64 = 0;
    let mut min_time = u64::MAX;
    let mut max_time = 0u64;
    let mut remote_with_req_info = 0usize;
    let mut strict_1000ms_exceed = 0usize;

    for r in rows {
        counts.record(r.status);
        if r.claimed_success {
            producer_claimed_success += 1;
        }
        if r.claim_disagreement {
            claim_disagreements += 1;
        }
        if r.forged_success_detected {
            forged_success_detected += 1;
        }
        match r.subregime {
            Subregime::RemoteNeeded => {
                remote_needed_planned += 1;
                if r.checker_accepted {
                    remote_needed_accepted += 1;
                }
                if r.request_information_decisions.unwrap_or(0) > 0 {
                    remote_with_req_info += 1;
                }
            }
            Subregime::LocalNeeded => {
                local_needed_planned += 1;
                if r.checker_accepted {
                    local_needed_accepted += 1;
                }
            }
        }
        time_sum += r.time_ms;
        min_time = min_time.min(r.time_ms);
        max_time = max_time.max(r.time_ms);
        if r.time_ms > 1000 {
            strict_1000ms_exceed += 1;
        }
    }
    counts.validate_denominator()?;
    Ok(ProfileArmConditionSummary {
        profile_id: first.profile_id.clone(),
        population_slice: first.population_slice.clone(),
        arm: first.arm.clone(),
        candidate_id: first.candidate_id.clone(),
        condition: first.condition,
        counts,
        producer_claimed_success,
        claim_disagreements,
        forged_success_detected,
        remote_needed_accepted,
        remote_needed_planned,
        local_needed_accepted,
        local_needed_planned,
        mean_time_ms: time_sum as f64 / rows.len() as f64,
        min_time_ms: min_time,
        max_time_ms: max_time,
        remote_needed_with_request_info: if count_request_info {
            Some(remote_with_req_info)
        } else {
            None
        },
        strict_1000ms_timeout_exceedances: strict_1000ms_exceed,
        receipt_sha256: receipt.canonical_sha256(),
    })
}

struct ProfileReceiptParams<'a> {
    profile_id: &'a str,
    population_slice: &'a str,
    arm: &'a str,
    candidate_id: &'a str,
    condition: Condition,
    attempt_id: &'a str,
    input_sha256: &'a str,
    timeout_ms: u64,
    budget: u64,
    counts: &'a ConsumerOutcomeCounts,
}

fn build_profile_receipt(
    manifest: &TwoConsumerManifest,
    p: &ProfileReceiptParams<'_>,
) -> EvaluationReceipt {
    let (env_id, consumer_commit, artifact_sha, untrusted_claims, schema_id) =
        if p.profile_id == PROFILE_PYTHON_SIM {
            (
                format!(
                    "rsi-python-sim:world:{}:{}",
                    p.population_slice,
                    p.condition.as_str()
                ),
                manifest.profile_a.consumer_commit.clone(),
                Some(manifest.profile_a.val_plan_sha256.clone()),
                vec!["outcome.all_correct".into(), "outcome.roots".into()],
                "rwkv-clm-sim-world-obs-act.v1",
            )
        } else {
            (
                format!(
                    "rsi-live-rust-eval:swarm:{}:{}",
                    p.population_slice,
                    p.condition.as_str()
                ),
                manifest.profile_b.consumer_commit.clone(),
                Some(manifest.profile_b.swarm_binary_sha256.clone()),
                vec!["eval.success".into(), "eval.tasks_correct".into()],
                "rwkv-clm-live-rust-eval-obs-act.v1",
            )
        };

    EvaluationReceipt {
        schema_version: RECEIPT_SCHEMA_VERSION.into(),
        task_id: format!(
            "{}:{}:{}",
            manifest.task_family,
            p.population_slice,
            p.condition.as_str()
        ),
        environment_id: env_id,
        checker_id: "environment-lab-rsi-independent-checker-v1".into(),
        task_generation: manifest.task_generation,
        attempt_id: format!("{}:{}:{}", p.attempt_id, p.arm, p.condition.as_str()),
        candidate_id: format!("{}({})", p.arm, p.candidate_id),
        input_sha256: p.input_sha256.into(),
        producer_revision: RevisionPin {
            repo: PINNED_RSI_REPO.into(),
            commit: manifest.producer_commit.clone(),
            artifact_sha256: Some(manifest.files["task_contracts.json"].sha256.clone()),
        },
        consumer_revision: RevisionPin {
            repo: PINNED_RSI_REPO.into(),
            commit: consumer_commit,
            artifact_sha256: artifact_sha,
        },
        observation_action_schema: ObservationActionSchema {
            schema_id: schema_id.into(),
            visible_observations: vec![
                "task.question".into(),
                "task.facts".into(),
                "local_shard.documents".into(),
                "peer_messages".into(),
            ],
            action_surface: vec![
                "search_local".into(),
                "fetch_evidence".into(),
                "request_information".into(),
                "wait".into(),
                "defer".into(),
                "complete".into(),
            ],
            hidden_from_agent: vec![
                "tasks[*].expected".into(),
                "subregime_label".into(),
                "sealed_checker_oracle".into(),
            ],
        },
        effective_limits: EffectiveLimits {
            timeout_ms: p.timeout_ms,
            budget: p.budget,
            max_events: manifest.effective_limits.max_events,
            max_depth: manifest.effective_limits.max_depth,
            max_payload_bytes: manifest.effective_limits.max_payload_bytes,
        },
        acceptance_contract: AcceptanceContract {
            contract_id: format!("nontrivial-local-vs-remote-independent-v1:{}", p.profile_id),
            version: 1,
            predicate: "exact scenario/task/assignee identity, within effective budget & timeout limits, !budget_exhausted, !event_cap_hit, !cancelled, completions >= 1, and rendered answer contains every expected fact value".into(),
            trust_boundary: TrustBoundary::OwnerReceiptSourceBound,
            untrusted_producer_claims: untrusted_claims,
        },
        outcome_counts: p.counts.to_receipt_outcome_counts(),
    }
}

fn paired_from_rows(
    comparison: &str,
    contracts: &[&FrozenFamilyContract],
    baseline_rows: &[ConsumerCheckedRow],
    candidate_rows: &[ConsumerCheckedRow],
) -> Result<PairedTestResult, String> {
    if baseline_rows.len() != candidate_rows.len() || baseline_rows.len() != contracts.len() {
        return Err(format!(
            "paired comparison `{comparison}` length mismatch: base={} cand={} contracts={}",
            baseline_rows.len(),
            candidate_rows.len(),
            contracts.len()
        ));
    }
    let mut by_cohort: BTreeMap<usize, (u64, PairedCounts)> = BTreeMap::new();
    for ((c, b), k) in contracts
        .iter()
        .zip(baseline_rows.iter())
        .zip(candidate_rows.iter())
    {
        if b.scenario_id != c.scenario_id || k.scenario_id != c.scenario_id {
            return Err(format!(
                "paired comparison `{comparison}` misaligned scenario_id: {} vs {} vs {}",
                c.scenario_id, b.scenario_id, k.scenario_id
            ));
        }
        let entry = by_cohort
            .entry(c.cohort_index)
            .or_insert_with(|| (c.cohort_seed, PairedCounts::default()));
        entry.1.record(k.checker_accepted, b.checker_accepted);
    }
    let cohorts: Vec<CohortPairedSummary> = by_cohort
        .into_iter()
        .map(
            |(cohort_index, (cohort_seed, counts))| CohortPairedSummary {
                cohort_index,
                cohort_seed,
                counts,
            },
        )
        .collect();
    Ok(evaluate_paired_cohorts(comparison, cohorts))
}

/// Exercise all non-normal outcome states (`rejected`, `failed`, `timed_out`, `cancelled`,
/// `unsupported`, `inconclusive`, `invalid`) through BOTH local consumer adapters.
pub fn run_adapter_boundary_controls(
    sample_a_contract: &FrozenFamilyContract,
    sample_a_accepted: &PythonSimReceipt,
    sample_b_contract: &FrozenFamilyContract,
    sample_b_accepted: &LiveRustReceipt,
) -> (Vec<BoundaryControlResult>, ConsumerOutcomeCounts) {
    let mut controls = Vec::new();
    let mut totals = ConsumerOutcomeCounts::default();

    let mut record = |id: &str,
                      profile: &str,
                      expected: ConsumerRowStatus,
                      observed: ConsumerRowStatus,
                      detail: String| {
        totals.planned += 1;
        totals.record(observed);
        controls.push(BoundaryControlResult {
            id: id.into(),
            profile_id: profile.into(),
            expected_status: expected,
            observed_status: observed,
            passed: expected == observed,
            detail,
        });
    };

    // --- Profile A (`rsi-python-sim`) boundary controls ---
    // 1. Clean accepted control
    let row = adapt_and_check_python_sim_row(sample_a_contract, sample_a_accepted, "ctrl-a");
    record(
        "python_sim_clean_accepted",
        PROFILE_PYTHON_SIM,
        ConsumerRowStatus::Accepted,
        row.status,
        "valid World replay receipt with exact expected facts".into(),
    );

    // 2. Unsupported mode (`rust_parity_defer = false`)
    let mut unsup_a = sample_a_accepted.clone();
    unsup_a.rust_parity_defer = false;
    let row = adapt_and_check_python_sim_row(sample_a_contract, &unsup_a, "ctrl-a");
    record(
        "python_sim_unsupported_parity_flag",
        PROFILE_PYTHON_SIM,
        ConsumerRowStatus::Unsupported,
        row.status,
        "rust_parity_defer=false rejected as unsupported, retained in denominator".into(),
    );

    // 3. Inconclusive (missing World answer witness while all_correct=true)
    let mut inconc_a = sample_a_accepted.clone();
    inconc_a.answer_witness_present = false;
    inconc_a.answer = None;
    inconc_a.all_correct = true;
    let row = adapt_and_check_python_sim_row(sample_a_contract, &inconc_a, "ctrl-a");
    record(
        "python_sim_inconclusive_missing_witness",
        PROFILE_PYTHON_SIM,
        ConsumerRowStatus::Inconclusive,
        row.status,
        "summary-only all_correct=true without World answer witness -> inconclusive".into(),
    );

    // 4. Forged success (wrong answer with all_correct=true -> Rejected)
    let mut forged_a = sample_a_accepted.clone();
    forged_a.answer = Some("forged summary missing expected values".into());
    forged_a.all_correct = true;
    let row = adapt_and_check_python_sim_row(sample_a_contract, &forged_a, "ctrl-a");
    record(
        "python_sim_forged_success_rejected",
        PROFILE_PYTHON_SIM,
        ConsumerRowStatus::Rejected,
        row.status,
        "claimed all_correct=true with wrong answer -> rejected (forged_success_detected)".into(),
    );

    // 5. Cancelled task (honest all_correct=false, cancelled=true -> Cancelled)
    let mut cancel_a = sample_a_accepted.clone();
    cancel_a.cancelled = true;
    cancel_a.all_correct = false;
    let row = adapt_and_check_python_sim_row(sample_a_contract, &cancel_a, "ctrl-a");
    record(
        "python_sim_cancelled_preserved",
        PROFILE_PYTHON_SIM,
        ConsumerRowStatus::Cancelled,
        row.status,
        "honest cancelled root task preserved explicitly as cancelled".into(),
    );

    // 6. Crossed identity (wrong scenario_hash -> Invalid)
    let mut invalid_a = sample_a_accepted.clone();
    invalid_a.scenario_hash = "0000000000000000".into();
    let row = adapt_and_check_python_sim_row(sample_a_contract, &invalid_a, "ctrl-a");
    record(
        "python_sim_crossed_identity_invalid",
        PROFILE_PYTHON_SIM,
        ConsumerRowStatus::Invalid,
        row.status,
        "crossed scenario_hash rejected as invalid".into(),
    );

    // --- Profile B (`rsi-live-rust-eval`) boundary controls ---
    // 7. Clean accepted control
    let row = adapt_and_check_live_rust_row(sample_b_contract, sample_b_accepted, "ctrl-b", false);
    record(
        "live_rust_clean_accepted",
        PROFILE_LIVE_RUST_EVAL,
        ConsumerRowStatus::Accepted,
        row.status,
        "valid Live-Rust eval.jsonl + local-trace.jsonl witness receipt".into(),
    );

    // 8. Unsupported transport (`--deterministic-eval --transport loopback`, eval.rs:722)
    let mut unsup_b = sample_b_accepted.clone();
    unsup_b.deterministic_eval = true;
    unsup_b.transport = "loopback".into();
    let row = adapt_and_check_live_rust_row(sample_b_contract, &unsup_b, "ctrl-b", false);
    record(
        "live_rust_unsupported_det_loopback",
        PROFILE_LIVE_RUST_EVAL,
        ConsumerRowStatus::Unsupported,
        row.status,
        "deterministic_eval + loopback refused as unsupported (eval.rs:722)".into(),
    );

    // 9. Inconclusive (eval.jsonl success=true without local-trace.jsonl answer witness)
    let mut inconc_b = sample_b_accepted.clone();
    inconc_b.trace_witness_present = false;
    inconc_b.trace_answer = None;
    inconc_b.success = true;
    let row = adapt_and_check_live_rust_row(sample_b_contract, &inconc_b, "ctrl-b", false);
    record(
        "live_rust_inconclusive_missing_trace",
        PROFILE_LIVE_RUST_EVAL,
        ConsumerRowStatus::Inconclusive,
        row.status,
        "eval.jsonl success=true missing local-trace.jsonl answer -> inconclusive".into(),
    );

    // 10. Honest timeout (strict frozen 1000ms enforcement on 4c multi-comm >1000ms receipt)
    let mut to_b = sample_b_accepted.clone();
    to_b.success = false;
    to_b.timed_out = true;
    to_b.elapsed_ms = 1502;
    let row = adapt_and_check_live_rust_row(sample_b_contract, &to_b, "ctrl-b", true);
    record(
        "live_rust_honest_timeout_preserved",
        PROFILE_LIVE_RUST_EVAL,
        ConsumerRowStatus::TimedOut,
        row.status,
        "elapsed_ms > 1000ms timeout preserved explicitly as timed_out".into(),
    );

    // 11. Forged budget overrun (matches real 4b bug: budget_exhausted=true + success=true -> Rejected)
    let mut bud_b = sample_b_accepted.clone();
    bud_b.budget = Some(9);
    bud_b.budget_used = 10;
    bud_b.budget_exhausted = true;
    bud_b.success = true;
    let row = adapt_and_check_live_rust_row(sample_b_contract, &bud_b, "ctrl-b", false);
    record(
        "live_rust_budget_overrun_claim_rejected",
        PROFILE_LIVE_RUST_EVAL,
        ConsumerRowStatus::Rejected,
        row.status,
        "eval.rs success=true with budget_exhausted=true caught as rejected".into(),
    );

    // 12. Honest failed runtime error (error != null, success=false -> Failed)
    let mut err_b = sample_b_accepted.clone();
    err_b.error = Some("actor ipc disconnect".into());
    err_b.success = false;
    let row = adapt_and_check_live_rust_row(sample_b_contract, &err_b, "ctrl-b", false);
    record(
        "live_rust_runtime_error_failed",
        PROFILE_LIVE_RUST_EVAL,
        ConsumerRowStatus::Failed,
        row.status,
        "eval.jsonl runtime error with success=false retained as failed".into(),
    );

    // 13. Crossed identity (mismatched episode_hash -> Invalid)
    let mut inv_b = sample_b_accepted.clone();
    inv_b.episode_hash = "deadbeefdeadbeef".into();
    let row = adapt_and_check_live_rust_row(sample_b_contract, &inv_b, "ctrl-b", false);
    record(
        "live_rust_crossed_episode_hash_invalid",
        PROFILE_LIVE_RUST_EVAL,
        ConsumerRowStatus::Invalid,
        row.status,
        "crossed eval.jsonl.identity.json episode_hash rejected as invalid".into(),
    );

    (controls, totals)
}

pub fn build_reuse_boundary_assessment() -> ReuseBoundaryAssessment {
    let mut local_map = BTreeMap::new();
    local_map.insert(
        PROFILE_PYTHON_SIM.into(),
        vec![
            "Enforce rust_parity_defer=true, comm_mode in {rules, disabled}, uniform budget=58, SimClock knobs".into(),
            "Require World replay answer witness (classify summary-only all_correct=true without witness as inconclusive)".into(),
            "Map cohort pool.jsonl + parent/child outcomes onto RsiEpisodeRecord".into(),
        ],
    );
    local_map.insert(
        PROFILE_LIVE_RUST_EVAL.into(),
        vec![
            "Refuse --deterministic-eval with non-local transport as unsupported (eval.rs:722)".into(),
            "Verify eval.jsonl.identity.json episode_hash AND track 4c timeout_ms=1000->120000 hash override via invariant normalized_parent".into(),
            "Join eval.jsonl receipts with traces/<ep>-<hash>/<cond>/local-trace.jsonl root task_completed answer witness".into(),
            "Handle multi-comm unbounded budget=null vs single-agent matched budget=multi.budget_used while strictly rejecting budget_exhausted claims".into(),
        ],
    );

    ReuseBoundaryAssessment {
        extract_shared_adapter_package: false,
        shared_product_neutral_core: vec![
            "Versioned EvaluationReceipt (environment-lab.receipt.v2) with explicit TrustBoundary and revision pins".into(),
            "Disjoint 8-state outcome taxonomy and strict planned == accounted denominator conservation".into(),
            "Independent pure-Rust root-task contract checker (src/rsi.rs::check_rsi_episode) ignoring producer success flags".into(),
            "Exact paired statistical evaluation (src/stats.rs: McNemar / binomial, within-cohort stratified convolution, cohort sign-flip)".into(),
            "Bounded strict RFC 8259 JSON parser (src/json.rs) and SHA-256 content addressing (src/sha256.rs)".into(),
        ],
        local_adapter_responsibilities: local_map,
        dimensions: vec![
            ReuseDimension {
                dimension: "task_family_and_identity".into(),
                classification: "shared".into(),
                profile_a_behavior: "rwkv-clm-swarm-scenario v1 (nontrivial_local_vs_remote), scenario_id + scenario_hash + normalized_parent".into(),
                profile_b_behavior: "Exact same rwkv-clm-swarm-scenario v1 format, episode + episode_hash + invariant normalized_parent".into(),
                boundary_decision: "Share task contract & identity verification core; track 4c runtime_scenario_hash override locally in Profile B adapter".into(),
            },
            ReuseDimension {
                dimension: "root_task_acceptance_predicate".into(),
                classification: "shared".into(),
                profile_a_behavior: "World.root_correct: root task DONE, !cancelled, rendered answer contains all expected fact values, within limits".into(),
                profile_b_behavior: "swarm-core eval.rs root task_completed answer contains all expected values (but eval.rs does not fail success on 4b single-agent budget_exhausted)".into(),
                boundary_decision: "Share single independent checker src/rsi.rs::check_rsi_episode; strictly reject budget-overrun claims in both profiles".into(),
            },
            ReuseDimension {
                dimension: "clock_and_timing_scale".into(),
                classification: "incompatible".into(),
                profile_a_behavior: "Logical SimClock (link_ms=2, fetch_ms=2): normal multi finishes in 16-836ms << 1000ms while slow local decoy stalls >1000ms".into(),
                profile_b_behavior: "Live-Rust GPU/IPC clock: normal multi takes 1,153-3,655ms (1.4-1.9s floor), causing 14/16 and 15/16 timeouts at 1000ms (4b) and requiring 120000ms cap (4c) where root survives the 1000ms decoy".into(),
                boundary_decision: "Keep clock & timeout interpretation local; never compare raw pass rates across 1000ms SimClock vs 1000ms/120000ms Live-Rust without timing-scale qualification".into(),
            },
            ReuseDimension {
                dimension: "budget_semantics".into(),
                classification: "incompatible".into(),
                profile_a_behavior: "Uniform fixed budget=58 on both multi and solo".into(),
                profile_b_behavior: "multi-comm budget=null (unbounded); single-agent dynamically inherits budget=multi.budget_used (down to budget=5..9 in 4b early timeouts)".into(),
                boundary_decision: "Keep budget mapping local in each profile adapter; never silently coerce null budget to 58".into(),
            },
            ReuseDimension {
                dimension: "peer_driver_and_execution_runtime".into(),
                classification: "incompatible".into(),
                profile_a_behavior: "In-process Python World with rules_comm simulated peers, rust_parity_defer=true, pre-embedded served action head".into(),
                profile_b_behavior: "Compiled Rust swarm binary (0958dffb…) with real local-process RWKV teammates and GB10 triton_pin kernel cache".into(),
                boundary_decision: "Keep runtime execution and peer driver ownership in RSI Lab; keep Environment Lab adapters strictly local and read-only on source-bound receipts".into(),
            },
            ReuseDimension {
                dimension: "answer_witness_and_receipt_storage".into(),
                classification: "incompatible".into(),
                profile_a_behavior: "cohort-*/parent.json & child.json store choices + summary outcome; rendered answers require World replay witness".into(),
                profile_b_behavior: "eval.jsonl stores summary counters/latencies; rendered answers live separately in traces/<ep>-<hash>/<cond>/local-trace.jsonl".into(),
                boundary_decision: "Keep witness extraction local per profile; classify any claimed-success receipt missing its witness as inconclusive (OutcomeKind::Unverified)".into(),
            },
        ],
    }
}

/// Evaluate the entire frozen two-consumer corpus through BOTH local profile adapters
/// onto Environment Lab's single qualified pure-Rust checker (`check_rsi_episode`).
#[allow(clippy::too_many_arguments)]
pub fn compare_two_consumers(
    manifest: &TwoConsumerManifest,
    contracts_store: &FrozenFamilyContractsStore,
    py_val: &PythonSimReceiptBundle,
    py_shared: &PythonSimReceiptBundle,
    live_det: &LiveRustReceiptBundle,
    live_prod: &LiveRustReceiptBundle,
    contracts_bytes: &[u8],
    py_val_bytes: &[u8],
    py_shared_bytes: &[u8],
    det_bytes: &[u8],
    prod_bytes: &[u8],
) -> Result<TwoConsumerComparisonReport, String> {
    verify_corpus_digests(
        manifest,
        contracts_bytes,
        py_val_bytes,
        py_shared_bytes,
        det_bytes,
        prod_bytes,
    )?;

    if contracts_store.contracts.len() != manifest.total_contracts {
        return Err(format!(
            "contract count {} != manifest total_contracts {}",
            contracts_store.contracts.len(),
            manifest.total_contracts
        ));
    }

    let mut contract_by_slice_and_id: BTreeMap<(&str, &str), &FrozenFamilyContract> =
        BTreeMap::new();
    for c in &contracts_store.contracts {
        if contract_by_slice_and_id
            .insert((c.population_slice.as_str(), c.scenario_id.as_str()), c)
            .is_some()
        {
            return Err(format!(
                "duplicate contract ({}, {})",
                c.population_slice, c.scenario_id
            ));
        }
    }

    let mut all_disagreements: Vec<ConsumerCheckedRow> = Vec::new();
    let mut receipts: Vec<EvaluationReceipt> = Vec::new();

    // --- 1. Profile A (`rsi-python-sim`) Wave E VAL (192 x 2 arms x 2 conds = 768) ---
    let mut py_val_grouped: BTreeMap<(String, Condition), Vec<ConsumerCheckedRow>> =
        BTreeMap::new();
    for r in &py_val.receipts {
        let contract = contract_by_slice_and_id
            .get(&(r.population_slice.as_str(), r.scenario_id.as_str()))
            .ok_or_else(|| {
                format!(
                    "missing contract for Python-sim receipt `{}`",
                    r.scenario_id
                )
            })?;
        let checked = adapt_and_check_python_sim_row(contract, r, &py_val.attempt_id);
        if checked.claim_disagreement {
            all_disagreements.push(checked.clone());
        }
        py_val_grouped
            .entry((r.arm.clone(), r.condition))
            .or_default()
            .push(checked);
    }

    let py_val_sha = sha256_hex(py_val_bytes);
    let mut profile_a_summaries = Vec::new();
    for arm in ["root", "binary_child_1"] {
        for cond in [Condition::Multi, Condition::Solo] {
            let rows = py_val_grouped
                .get(&(arm.to_string(), cond))
                .ok_or_else(|| format!("missing Profile A VAL group ({arm}, {})", cond.as_str()))?;
            let mut counts = ConsumerOutcomeCounts::new(rows.len());
            for row in rows {
                counts.record(row.status);
            }
            counts.validate_denominator()?;
            let rec = build_profile_receipt(
                manifest,
                &ProfileReceiptParams {
                    profile_id: PROFILE_PYTHON_SIM,
                    population_slice: "wave_e_val_192",
                    arm,
                    candidate_id: &rows[0].candidate_id,
                    condition: cond,
                    attempt_id: &py_val.attempt_id,
                    input_sha256: &py_val_sha,
                    timeout_ms: py_val.timeout_ms,
                    budget: py_val.budget,
                    counts: &counts,
                },
            );
            profile_a_summaries.push(summarize_rows(rows, &rec, false)?);
            receipts.push(rec);
        }
    }

    // --- 2. Profile B (`rsi-live-rust-eval`) 4b det (16 x 2 arms x 2 conds = 64) ---
    let mut det_grouped: BTreeMap<(String, Condition), Vec<ConsumerCheckedRow>> = BTreeMap::new();
    for r in &live_det.receipts {
        let contract = contract_by_slice_and_id
            .get(&(r.population_slice.as_str(), r.episode.as_str()))
            .ok_or_else(|| format!("missing contract for Live-Rust 4b receipt `{}`", r.episode))?;
        let checked = adapt_and_check_live_rust_row(contract, r, &live_det.attempt_id, true);
        if checked.claim_disagreement {
            all_disagreements.push(checked.clone());
        }
        det_grouped
            .entry((r.arm.clone(), checked.condition))
            .or_default()
            .push(checked);
    }

    let det_sha = sha256_hex(det_bytes);
    let mut profile_b_det_summaries = Vec::new();
    for arm in ["root", "binary_child_1"] {
        for cond in [Condition::Multi, Condition::Solo] {
            let rows = det_grouped
                .get(&(arm.to_string(), cond))
                .ok_or_else(|| format!("missing Profile B 4b group ({arm}, {})", cond.as_str()))?;
            let mut counts = ConsumerOutcomeCounts::new(rows.len());
            for row in rows {
                counts.record(row.status);
            }
            counts.validate_denominator()?;
            let rec = build_profile_receipt(
                manifest,
                &ProfileReceiptParams {
                    profile_id: PROFILE_LIVE_RUST_EVAL,
                    population_slice: "live_rust_4b_det_16",
                    arm,
                    candidate_id: &rows[0].candidate_id,
                    condition: cond,
                    attempt_id: &live_det.attempt_id,
                    input_sha256: &det_sha,
                    timeout_ms: live_det.timeout_ms,
                    budget: manifest.effective_limits.budget,
                    counts: &counts,
                },
            );
            profile_b_det_summaries.push(summarize_rows(rows, &rec, cond == Condition::Multi)?);
            receipts.push(rec);
        }
    }

    // --- 3. Profile B (`rsi-live-rust-eval`) 4c prod (16 x 2 arms x 2 conds = 64) ---
    let mut prod_grouped: BTreeMap<(String, Condition), Vec<ConsumerCheckedRow>> = BTreeMap::new();
    for r in &live_prod.receipts {
        let contract = contract_by_slice_and_id
            .get(&(r.population_slice.as_str(), r.episode.as_str()))
            .ok_or_else(|| format!("missing contract for Live-Rust 4c receipt `{}`", r.episode))?;
        let checked = adapt_and_check_live_rust_row(contract, r, &live_prod.attempt_id, false);
        if checked.claim_disagreement {
            all_disagreements.push(checked.clone());
        }
        prod_grouped
            .entry((r.arm.clone(), checked.condition))
            .or_default()
            .push(checked);
    }

    let prod_sha = sha256_hex(prod_bytes);
    let mut profile_b_prod_summaries = Vec::new();
    for arm in ["root", "binary_child_1"] {
        for cond in [Condition::Multi, Condition::Solo] {
            let rows = prod_grouped
                .get(&(arm.to_string(), cond))
                .ok_or_else(|| format!("missing Profile B 4c group ({arm}, {})", cond.as_str()))?;
            let mut counts = ConsumerOutcomeCounts::new(rows.len());
            for row in rows {
                counts.record(row.status);
            }
            counts.validate_denominator()?;
            let rec = build_profile_receipt(
                manifest,
                &ProfileReceiptParams {
                    profile_id: PROFILE_LIVE_RUST_EVAL,
                    population_slice: "live_rust_4c_prod_16",
                    arm,
                    candidate_id: &rows[0].candidate_id,
                    condition: cond,
                    attempt_id: &live_prod.attempt_id,
                    input_sha256: &prod_sha,
                    timeout_ms: live_prod.timeout_ms,
                    budget: manifest.effective_limits.budget,
                    counts: &counts,
                },
            );
            profile_b_prod_summaries.push(summarize_rows(rows, &rec, cond == Condition::Multi)?);
            receipts.push(rec);
        }
    }

    // --- 4. Paired Comparisons ---
    let val_contracts: Vec<&FrozenFamilyContract> = contracts_store
        .contracts
        .iter()
        .filter(|c| c.population_slice == "wave_e_val_192")
        .collect();
    let det_contracts: Vec<&FrozenFamilyContract> = contracts_store
        .contracts
        .iter()
        .filter(|c| c.population_slice == "live_rust_4b_det_16")
        .collect();
    let prod_contracts: Vec<&FrozenFamilyContract> = contracts_store
        .contracts
        .iter()
        .filter(|c| c.population_slice == "live_rust_4c_prod_16")
        .collect();

    let paired_comparisons = vec![
        paired_from_rows(
            "profile_a_python_sim_val_multi",
            &val_contracts,
            &py_val_grouped[&("root".into(), Condition::Multi)],
            &py_val_grouped[&("binary_child_1".into(), Condition::Multi)],
        )?,
        paired_from_rows(
            "profile_a_python_sim_val_solo",
            &val_contracts,
            &py_val_grouped[&("root".into(), Condition::Solo)],
            &py_val_grouped[&("binary_child_1".into(), Condition::Solo)],
        )?,
        paired_from_rows(
            "profile_b_live_rust_4b_det_multi",
            &det_contracts,
            &det_grouped[&("root".into(), Condition::Multi)],
            &det_grouped[&("binary_child_1".into(), Condition::Multi)],
        )?,
        paired_from_rows(
            "profile_b_live_rust_4b_det_solo_checked",
            &det_contracts,
            &det_grouped[&("root".into(), Condition::Solo)],
            &det_grouped[&("binary_child_1".into(), Condition::Solo)],
        )?,
        paired_from_rows(
            "profile_b_live_rust_4c_prod_multi",
            &prod_contracts,
            &prod_grouped[&("root".into(), Condition::Multi)],
            &prod_grouped[&("binary_child_1".into(), Condition::Multi)],
        )?,
        paired_from_rows(
            "profile_b_live_rust_4c_prod_solo",
            &prod_contracts,
            &prod_grouped[&("root".into(), Condition::Solo)],
            &prod_grouped[&("binary_child_1".into(), Condition::Solo)],
        )?,
    ];

    // --- 5. Shared-Suite Cross-Consumer Identity & Timing Check (exact same 32 scenarios) ---
    let mut py_shared_rows = Vec::with_capacity(py_shared.receipts.len());
    for r in &py_shared.receipts {
        let contract = contract_by_slice_and_id
            .get(&(r.population_slice.as_str(), r.scenario_id.as_str()))
            .ok_or_else(|| {
                format!(
                    "missing contract for shared-suite Python-sim receipt `{}`",
                    r.scenario_id
                )
            })?;
        let checked = adapt_and_check_python_sim_row(contract, r, &py_shared.attempt_id);
        if checked.claim_disagreement {
            all_disagreements.push(checked.clone());
        }
        py_shared_rows.push(checked);
    }

    let mut shared_ids_a: BTreeSet<(String, String, String)> = BTreeSet::new();
    for r in &py_shared_rows {
        shared_ids_a.insert((
            r.scenario_id.clone(),
            r.scenario_hash.clone(),
            r.normalized_parent.clone(),
        ));
    }
    let mut shared_ids_b: BTreeSet<(String, String, String)> = BTreeSet::new();
    let mut runtime_hash_overrides_4c: BTreeSet<String> = BTreeSet::new();
    for r in det_grouped.values().chain(prod_grouped.values()).flatten() {
        shared_ids_b.insert((
            r.scenario_id.clone(),
            r.scenario_hash.clone(),
            r.normalized_parent.clone(),
        ));
        if r.timeout_override_detected {
            runtime_hash_overrides_4c.insert(r.scenario_id.clone());
        }
    }
    let exact_matches = shared_ids_a.intersection(&shared_ids_b).count();

    let count_shared = |arm: &str, cond: Condition| {
        py_shared_rows
            .iter()
            .filter(|r| r.arm == arm && r.condition == cond && r.checker_accepted)
            .count()
    };
    let py_shared_multi_times: Vec<u64> = py_shared_rows
        .iter()
        .filter(|r| r.condition == Condition::Multi)
        .map(|r| r.time_ms)
        .collect();
    let det_multi_times: Vec<u64> = det_grouped
        .iter()
        .filter(|((_, c), _)| *c == Condition::Multi)
        .flat_map(|(_, rows)| rows.iter().map(|r| r.time_ms))
        .collect();
    let prod_multi_times: Vec<u64> = prod_grouped
        .iter()
        .filter(|((_, c), _)| *c == Condition::Multi)
        .flat_map(|(_, rows)| rows.iter().map(|r| r.time_ms))
        .collect();

    let shared_suite_cross_check = SharedSuiteCrossCheck {
        shared_scenarios: shared_ids_b.len(),
        exact_scenario_id_matches: exact_matches,
        exact_frozen_hash_matches: exact_matches,
        exact_normalized_parent_matches: exact_matches,
        runtime_timeout_hash_overrides_in_4c: runtime_hash_overrides_4c.len(),
        python_sim_rules_multi_accepted: count_shared("rules", Condition::Multi),
        python_sim_rules_solo_accepted: count_shared("rules", Condition::Solo),
        python_sim_apr_multi_accepted: count_shared("always_prefer_request", Condition::Multi),
        python_sim_apr_solo_accepted: count_shared("always_prefer_request", Condition::Solo),
        python_sim_multi_time_ms_min: py_shared_multi_times.iter().copied().min().unwrap_or(0),
        python_sim_multi_time_ms_max: py_shared_multi_times.iter().copied().max().unwrap_or(0),
        live_rust_4b_multi_time_ms_min: det_multi_times.iter().copied().min().unwrap_or(0),
        live_rust_4b_multi_time_ms_max: det_multi_times.iter().copied().max().unwrap_or(0),
        live_rust_4c_multi_time_ms_min: prod_multi_times.iter().copied().min().unwrap_or(0),
        live_rust_4c_multi_time_ms_max: prod_multi_times.iter().copied().max().unwrap_or(0),
    };

    // --- 6. Adapter Boundary & Non-Normal Outcome Conformance Controls ---
    let sample_a_rec = py_val
        .receipts
        .iter()
        .find(|r| r.arm == "binary_child_1" && r.condition == Condition::Multi && r.all_correct)
        .ok_or("no accepted Profile A sample found for boundary controls")?;
    let sample_a_contract = contract_by_slice_and_id[&(
        sample_a_rec.population_slice.as_str(),
        sample_a_rec.scenario_id.as_str(),
    )];
    let sample_b_rec = live_prod
        .receipts
        .iter()
        .find(|r| r.arm == "binary_child_1" && r.condition == "multi-comm" && r.success)
        .ok_or("no accepted Profile B sample found for boundary controls")?;
    let sample_b_contract = contract_by_slice_and_id[&(
        sample_b_rec.population_slice.as_str(),
        sample_b_rec.episode.as_str(),
    )];

    let (boundary_controls, boundary_outcome_totals) = run_adapter_boundary_controls(
        sample_a_contract,
        sample_a_rec,
        sample_b_contract,
        sample_b_rec,
    );
    boundary_outcome_totals.validate_denominator()?;

    // --- 7. Verify EvaluationReceipt Round Trip ---
    let mut receipts_round_trip_verified = true;
    for rec in &receipts {
        let rt = EvaluationReceipt::from_json(&rec.to_json())?;
        if rt != *rec {
            receipts_round_trip_verified = false;
        }
    }

    // --- 8. Latency Delta on 4c prod multi-comm ---
    let prod_root_mean = profile_b_prod_summaries[0].mean_time_ms;
    let prod_child_mean = profile_b_prod_summaries[2].mean_time_ms;
    let prod_delta_ms = prod_child_mean - prod_root_mean;
    let prod_delta_pct = if prod_root_mean > 0.0 {
        (prod_delta_ms / prod_root_mean) * 100.0
    } else {
        0.0
    };

    let adapter_work_units = vec![
        AdapterWorkUnits {
            profile_id: PROFILE_PYTHON_SIM.into(),
            receipts_mapped: py_val.receipts.len() + py_shared.receipts.len(),
            contracts_checked: py_val.receipts.len() + py_shared.receipts.len(),
            input_bytes_parsed: py_val_bytes.len() + py_shared_bytes.len(),
            witness_lookups: py_val.receipts.len() + py_shared.receipts.len(),
        },
        AdapterWorkUnits {
            profile_id: PROFILE_LIVE_RUST_EVAL.into(),
            receipts_mapped: live_det.receipts.len() + live_prod.receipts.len(),
            contracts_checked: live_det.receipts.len() + live_prod.receipts.len(),
            input_bytes_parsed: det_bytes.len() + prod_bytes.len(),
            witness_lookups: live_det.receipts.len() + live_prod.receipts.len(),
        },
    ];

    let total_executed_receipts = py_val.receipts.len()
        + py_shared.receipts.len()
        + live_det.receipts.len()
        + live_prod.receipts.len();
    let passed = receipts_round_trip_verified
        && boundary_controls.iter().all(|c| c.passed)
        && shared_suite_cross_check.exact_scenario_id_matches == 32;

    Ok(TwoConsumerComparisonReport {
        passed,
        corpus_id: manifest.corpus_id.clone(),
        task_family: manifest.task_family.clone(),
        producer_repo: manifest.producer_repo.clone(),
        producer_commit: manifest.producer_commit.clone(),
        generator_version: manifest.generator_version.clone(),
        total_contracts: contracts_store.contracts.len(),
        total_executed_receipts,
        profile_a_summaries,
        profile_b_det_summaries,
        profile_b_prod_summaries,
        paired_comparisons,
        claim_disagreements: all_disagreements,
        shared_suite_cross_check,
        boundary_controls,
        boundary_outcome_totals,
        reuse_assessment: build_reuse_boundary_assessment(),
        adapter_work_units,
        receipts,
        receipts_round_trip_verified,
        prod_4c_mean_multi_latency_delta_ms: prod_delta_ms,
        prod_4c_mean_multi_latency_delta_pct: prod_delta_pct,
    })
}

// --------------------------------------------------------------------------- Bounded JSON Parsers

fn req_str(obj: &JsonValue, key: &str) -> Result<String, String> {
    obj.req_field(key)?
        .as_str()
        .map(ToString::to_string)
        .ok_or_else(|| format!("field `{key}` must be a string"))
}

fn opt_str(obj: &JsonValue, key: &str) -> Result<Option<String>, String> {
    let val = obj.req_field(key)?;
    if val.is_null() {
        Ok(None)
    } else {
        Ok(Some(
            val.as_str()
                .ok_or_else(|| format!("field `{key}` must be string or null"))?
                .to_string(),
        ))
    }
}

fn req_u64(obj: &JsonValue, key: &str) -> Result<u64, String> {
    obj.req_field(key)?
        .as_u64()
        .ok_or_else(|| format!("field `{key}` must be a non-negative integer"))
}

fn opt_u64(obj: &JsonValue, key: &str) -> Result<Option<u64>, String> {
    let val = obj.req_field(key)?;
    if val.is_null() {
        Ok(None)
    } else {
        Ok(Some(val.as_u64().ok_or_else(|| {
            format!("field `{key}` must be non-negative integer or null")
        })?))
    }
}

fn req_usize(obj: &JsonValue, key: &str) -> Result<usize, String> {
    usize::try_from(req_u64(obj, key)?).map_err(|_| format!("field `{key}` overflows usize"))
}

fn req_u32(obj: &JsonValue, key: &str) -> Result<u32, String> {
    u32::try_from(req_u64(obj, key)?).map_err(|_| format!("field `{key}` overflows u32"))
}

fn req_bool(obj: &JsonValue, key: &str) -> Result<bool, String> {
    obj.req_field(key)?
        .as_bool()
        .ok_or_else(|| format!("field `{key}` must be a boolean"))
}

pub fn parse_two_consumer_manifest(
    raw: &[u8],
    limits: ParseLimits,
) -> Result<TwoConsumerManifest, String> {
    let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
    let schema = req_str(&val, "schema_version")?;
    if schema != TWO_CONSUMER_MANIFEST_SCHEMA {
        return Err(format!(
            "unsupported manifest schema `{schema}` (expected `{TWO_CONSUMER_MANIFEST_SCHEMA}`)"
        ));
    }

    let cp = val.req_field("candidate_pair")?;
    let candidate_pair = CandidatePairMeta {
        baseline_id: req_str(cp, "baseline_id")?,
        baseline_model_sha256: req_str(cp, "baseline_model_sha256")?,
        baseline_bundle_sha256: req_str(cp, "baseline_bundle_sha256")?,
        candidate_id: req_str(cp, "candidate_id")?,
        candidate_residual_sha256: req_str(cp, "candidate_residual_sha256")?,
        candidate_bundle_sha256: req_str(cp, "candidate_bundle_sha256")?,
        action_head_sha256: req_str(cp, "action_head_sha256")?,
    };

    let profiles = val.req_field("profiles")?;
    let pa = profiles.req_field("rsi_python_sim")?;
    let val_cohort_seeds = pa
        .req_field("val_cohort_seeds")?
        .as_array()
        .ok_or("`val_cohort_seeds` must be an array")?
        .iter()
        .map(|v| {
            v.as_u64()
                .ok_or_else(|| "cohort seed must be u64".to_string())
        })
        .collect::<Result<Vec<_>, _>>()?;
    let upstream_hosts = pa
        .req_field("upstream_hosts")?
        .as_array()
        .ok_or("`upstream_hosts` must be an array")?
        .iter()
        .map(|v| {
            v.as_str()
                .map(ToString::to_string)
                .ok_or_else(|| "host must be string".to_string())
        })
        .collect::<Result<Vec<_>, _>>()?;
    let profile_a = ProfileASpec {
        profile_id: req_str(pa, "profile_id")?,
        consumer_repo: req_str(pa, "consumer_repo")?,
        consumer_commit: req_str(pa, "consumer_commit")?,
        runtime_surface: req_str(pa, "runtime_surface")?,
        rust_parity_defer: req_bool(pa, "rust_parity_defer")?,
        peer_driver: req_str(pa, "peer_driver")?,
        clock_model: req_str(pa, "clock_model")?,
        timeout_ms: req_u64(pa, "timeout_ms")?,
        budget_policy: req_str(pa, "budget_policy")?,
        val_run_id: req_str(pa, "val_run_id")?,
        val_plan_sha256: req_str(pa, "val_plan_sha256")?,
        val_cohort_seeds,
        upstream_worker_seconds_ms: req_u64(pa, "upstream_worker_seconds_ms")?,
        upstream_wall_max_host_ms: req_u64(pa, "upstream_wall_max_host_ms")?,
        upstream_hosts,
    };

    let pb = profiles.req_field("rsi_live_rust_eval")?;
    let profile_b = ProfileBSpec {
        profile_id: req_str(pb, "profile_id")?,
        consumer_repo: req_str(pb, "consumer_repo")?,
        consumer_commit: req_str(pb, "consumer_commit")?,
        orchestrator_commit: req_str(pb, "orchestrator_commit")?,
        runtime_surface: req_str(pb, "runtime_surface")?,
        swarm_binary_sha256: req_str(pb, "swarm_binary_sha256")?,
        triton_pin_manifest_sha256: req_str(pb, "triton_pin_manifest_sha256")?,
        triton_pin_misses: req_u64(pb, "triton_pin_misses")?,
        triton_pin_rewritten: req_u64(pb, "triton_pin_rewritten")?,
        peer_driver: req_str(pb, "peer_driver")?,
        clock_model: req_str(pb, "clock_model")?,
        budget_policy: req_str(pb, "budget_policy")?,
        aa_noise_floor_run_id: req_str(pb, "aa_noise_floor_run_id")?,
        aa_noise_floor_plan_sha256: req_str(pb, "aa_noise_floor_plan_sha256")?,
        aa_discordant_pairs: req_u64(pb, "aa_discordant_pairs")?,
        aa_total_pairs: req_u64(pb, "aa_total_pairs")?,
        det_run_id: req_str(pb, "det_run_id")?,
        det_plan_sha256: req_str(pb, "det_plan_sha256")?,
        det_timeout_ms: req_u64(pb, "det_timeout_ms")?,
        prod_run_id: req_str(pb, "prod_run_id")?,
        prod_plan_sha256: req_str(pb, "prod_plan_sha256")?,
        prod_timeout_ms: req_u64(pb, "prod_timeout_ms")?,
        upstream_host: req_str(pb, "upstream_host")?,
        upstream_gpu: req_str(pb, "upstream_gpu")?,
    };

    let files_obj = val
        .req_field("files")?
        .as_object()
        .ok_or("manifest `files` must be an object")?;
    let mut files = BTreeMap::new();
    for (name, meta) in files_obj {
        files.insert(
            name.clone(),
            FileDigestMeta {
                sha256: req_str(meta, "sha256")?,
                bytes: req_usize(meta, "bytes")?,
                count: req_usize(meta, "count")?,
            },
        );
    }

    Ok(TwoConsumerManifest {
        corpus_id: req_str(&val, "corpus_id")?,
        task_family: req_str(&val, "task_family")?,
        generator_version: req_str(&val, "generator_version")?,
        task_generation: req_u32(&val, "task_generation")?,
        producer_repo: req_str(&val, "producer_repo")?,
        producer_commit: req_str(&val, "producer_commit")?,
        total_contracts: req_usize(&val, "total_contracts")?,
        effective_limits: EffectiveLimits::from_json(val.req_field("effective_limits")?)?,
        candidate_pair,
        profile_a,
        profile_b,
        files,
    })
}

pub fn parse_family_contracts(
    raw: &[u8],
    limits: ParseLimits,
) -> Result<FrozenFamilyContractsStore, String> {
    let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
    let schema = req_str(&val, "schema_version")?;
    if schema != TWO_CONSUMER_CONTRACTS_SCHEMA {
        return Err(format!(
            "unsupported contracts schema `{schema}` (expected `{TWO_CONSUMER_CONTRACTS_SCHEMA}`)"
        ));
    }
    let arr = val
        .req_field("contracts")?
        .as_array()
        .ok_or("`contracts` must be an array")?;
    let mut contracts = Vec::with_capacity(arr.len());
    for item in arr {
        let rts_arr = item
            .req_field("root_tasks")?
            .as_array()
            .ok_or("`root_tasks` must be an array")?;
        let mut root_tasks = Vec::with_capacity(rts_arr.len());
        for rt in rts_arr {
            let exp_obj = rt
                .req_field("expected")?
                .as_object()
                .ok_or("`expected` must be an object")?;
            let mut expected = BTreeMap::new();
            for (k, v) in exp_obj {
                expected.insert(
                    k.clone(),
                    v.as_str()
                        .ok_or("expected value must be a string")?
                        .to_string(),
                );
            }
            root_tasks.push(SealedRootTaskContract {
                id: req_str(rt, "id")?,
                multi_assignee: req_str(rt, "multi_assignee")?,
                solo_assignee: req_str(rt, "solo_assignee")?,
                expected,
            });
        }
        contracts.push(FrozenFamilyContract {
            population_slice: req_str(item, "population_slice")?,
            scenario_id: req_str(item, "scenario_id")?,
            cohort_index: req_usize(item, "cohort_index")?,
            cohort_seed: req_u64(item, "cohort_seed")?,
            episode_index: req_usize(item, "episode_index")?,
            seed: req_u64(item, "seed")?,
            subregime: Subregime::parse(&req_str(item, "subregime")?)?,
            task_generation: req_u32(item, "task_generation")?,
            scenario_hash: req_str(item, "scenario_hash")?,
            runtime_scenario_hash: opt_str(item, "runtime_scenario_hash")?,
            normalized_parent: req_str(item, "normalized_parent")?,
            timeout_ms: req_u64(item, "timeout_ms")?,
            budget: req_u64(item, "budget")?,
            max_events: req_u64(item, "max_events")?,
            s0_latency_ms: req_u64(item, "s0_latency_ms")?,
            root_tasks,
        });
    }
    Ok(FrozenFamilyContractsStore {
        corpus_id: req_str(&val, "corpus_id")?,
        task_family: req_str(&val, "task_family")?,
        producer_repo: req_str(&val, "producer_repo")?,
        producer_commit: req_str(&val, "producer_commit")?,
        generator_version: req_str(&val, "generator_version")?,
        task_generation: req_u32(&val, "task_generation")?,
        contracts,
    })
}

pub fn parse_python_sim_receipts(
    raw: &[u8],
    limits: ParseLimits,
) -> Result<PythonSimReceiptBundle, String> {
    let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
    let schema = req_str(&val, "schema_version")?;
    if schema != PYTHON_SIM_RECEIPTS_SCHEMA {
        return Err(format!(
            "unsupported python-sim receipts schema `{schema}` (expected `{PYTHON_SIM_RECEIPTS_SCHEMA}`)"
        ));
    }
    let arr = val
        .req_field("receipts")?
        .as_array()
        .ok_or("`receipts` must be an array")?;
    let mut receipts = Vec::with_capacity(arr.len());
    for item in arr {
        receipts.push(PythonSimReceipt {
            population_slice: req_str(item, "population_slice")?,
            arm: req_str(item, "arm")?,
            candidate_id: req_str(item, "candidate_id")?,
            uid: req_str(item, "uid")?,
            scenario_id: req_str(item, "scenario_id")?,
            cohort_index: req_usize(item, "cohort_index")?,
            episode_index: req_usize(item, "episode_index")?,
            condition: Condition::parse(&req_str(item, "condition")?)?,
            comm_mode: req_str(item, "comm_mode")?,
            rust_parity_defer: req_bool(item, "rust_parity_defer")?,
            subregime: Subregime::parse(&req_str(item, "subregime")?)?,
            seed: req_u64(item, "seed")?,
            task_generation: req_u32(item, "task_generation")?,
            scenario_hash: req_str(item, "scenario_hash")?,
            normalized_parent: req_str(item, "normalized_parent")?,
            all_correct: req_bool(item, "all_correct")?,
            time_ms: req_u64(item, "time_ms")?,
            budget: req_u64(item, "budget")?,
            budget_used: req_u64(item, "budget_used")?,
            budget_exhausted: req_bool(item, "budget_exhausted")?,
            event_cap_hit: req_bool(item, "event_cap_hit")?,
            timed_out: req_bool(item, "timed_out")?,
            events_ingested: req_u64(item, "events_ingested")?,
            steps: req_u64(item, "steps")?,
            messages: req_u64(item, "messages")?,
            bytes: req_u64(item, "bytes")?,
            backend_calls: req_u64(item, "backend_calls")?,
            root_task_id: req_str(item, "root_task_id")?,
            assignee: req_str(item, "assignee")?,
            answer: opt_str(item, "answer")?,
            answer_witness_present: req_bool(item, "answer_witness_present")?,
            completions: req_u64(item, "completions")?,
            cancelled: req_bool(item, "cancelled")?,
        });
    }
    Ok(PythonSimReceiptBundle {
        profile_id: req_str(&val, "profile_id")?,
        run_id: req_str(&val, "run_id")?,
        plan_sha256: req_str(&val, "plan_sha256")?,
        consumer_repo: req_str(&val, "consumer_repo")?,
        consumer_commit: req_str(&val, "consumer_commit")?,
        attempt_id: req_str(&val, "attempt_id")?,
        rust_parity_defer: req_bool(&val, "rust_parity_defer")?,
        timeout_ms: req_u64(&val, "timeout_ms")?,
        budget: req_u64(&val, "budget")?,
        receipts,
    })
}

pub fn parse_live_rust_receipts(
    raw: &[u8],
    limits: ParseLimits,
) -> Result<LiveRustReceiptBundle, String> {
    let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
    let schema = req_str(&val, "schema_version")?;
    if schema != LIVE_RUST_RECEIPTS_SCHEMA {
        return Err(format!(
            "unsupported live-rust receipts schema `{schema}` (expected `{LIVE_RUST_RECEIPTS_SCHEMA}`)"
        ));
    }
    let arr = val
        .req_field("receipts")?
        .as_array()
        .ok_or("`receipts` must be an array")?;
    let mut receipts = Vec::with_capacity(arr.len());
    for item in arr {
        receipts.push(LiveRustReceipt {
            population_slice: req_str(item, "population_slice")?,
            arm: req_str(item, "arm")?,
            candidate_id: req_str(item, "candidate_id")?,
            episode: req_str(item, "episode")?,
            cohort_index: req_usize(item, "cohort_index")?,
            episode_index: req_usize(item, "episode_index")?,
            subregime: Subregime::parse(&req_str(item, "subregime")?)?,
            seed: req_u64(item, "seed")?,
            task_generation: req_u32(item, "task_generation")?,
            episode_hash: req_str(item, "episode_hash")?,
            frozen_scenario_hash: req_str(item, "frozen_scenario_hash")?,
            normalized_parent: req_str(item, "normalized_parent")?,
            condition: req_str(item, "condition")?,
            transport: req_str(item, "transport")?,
            backend: req_str(item, "backend")?,
            comm_policy: req_str(item, "comm_policy")?,
            deterministic_eval: req_bool(item, "deterministic_eval")?,
            runtime_timeout_ms: req_u64(item, "runtime_timeout_ms")?,
            success: req_bool(item, "success")?,
            tasks: req_u64(item, "tasks")?,
            tasks_correct: req_u64(item, "tasks_correct")?,
            timed_out: req_bool(item, "timed_out")?,
            elapsed_ms: req_u64(item, "elapsed_ms")?,
            budget: opt_u64(item, "budget")?,
            budget_used: req_u64(item, "budget_used")?,
            budget_exhausted: req_bool(item, "budget_exhausted")?,
            events_ingested: req_u64(item, "events_ingested")?,
            messages: req_u64(item, "messages")?,
            bytes: req_u64(item, "bytes")?,
            backend_calls: req_u64(item, "backend_calls")?,
            backend_time_us: req_u64(item, "backend_time_us")?,
            ingest_calls: req_u64(item, "ingest_calls")?,
            ingest_time_us: req_u64(item, "ingest_time_us")?,
            decision_us_p50: req_u64(item, "decision_us_p50")?,
            invalid_actions: req_u64(item, "invalid_actions")?,
            request_timeouts: req_u64(item, "request_timeouts")?,
            error: opt_str(item, "error")?,
            request_information_decisions: req_u64(item, "request_information_decisions")?,
            root_task_id: req_str(item, "root_task_id")?,
            assignee: req_str(item, "assignee")?,
            trace_witness_present: req_bool(item, "trace_witness_present")?,
            trace_answer: opt_str(item, "trace_answer")?,
            trace_status: opt_str(item, "trace_status")?,
            trace_completions: req_u64(item, "trace_completions")?,
            trace_cancelled: req_bool(item, "trace_cancelled")?,
            trace_last_t_ms: req_u64(item, "trace_last_t_ms")?,
        });
    }
    Ok(LiveRustReceiptBundle {
        profile_id: req_str(&val, "profile_id")?,
        mode: req_str(&val, "mode")?,
        run_id: req_str(&val, "run_id")?,
        plan_sha256: req_str(&val, "plan_sha256")?,
        consumer_repo: req_str(&val, "consumer_repo")?,
        consumer_commit: req_str(&val, "consumer_commit")?,
        orchestrator_commit: req_str(&val, "orchestrator_commit")?,
        swarm_binary_sha256: req_str(&val, "swarm_binary_sha256")?,
        triton_pin_manifest_sha256: req_str(&val, "triton_pin_manifest_sha256")?,
        triton_pin_misses: req_u64(&val, "triton_pin_misses")?,
        triton_pin_rewritten: req_u64(&val, "triton_pin_rewritten")?,
        attempt_id: req_str(&val, "attempt_id")?,
        timeout_ms: req_u64(&val, "timeout_ms")?,
        receipts,
    })
}

/// Pure data structure for live adapter preparation/checking timing provenance
/// measured in the imperative CLI shell (`src/main.rs`) via monotonic clock.
#[derive(Clone, Debug, PartialEq)]
pub struct AdapterTimingEntry {
    pub profile_id: String,
    pub parse_us: u64,
    pub adapt_and_check_us: u64,
    pub total_us: u64,
    pub receipts_processed: usize,
    pub bytes_parsed: usize,
    pub us_per_receipt: f64,
}

impl AdapterTimingEntry {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "profile_id".into(),
            JsonValue::String(self.profile_id.clone()),
        );
        map.insert("parse_us".into(), JsonValue::Uint(self.parse_us));
        map.insert(
            "adapt_and_check_us".into(),
            JsonValue::Uint(self.adapt_and_check_us),
        );
        map.insert("total_us".into(), JsonValue::Uint(self.total_us));
        map.insert(
            "receipts_processed".into(),
            JsonValue::Uint(self.receipts_processed as u64),
        );
        map.insert(
            "bytes_parsed".into(),
            JsonValue::Uint(self.bytes_parsed as u64),
        );
        map.insert(
            "us_per_receipt".into(),
            JsonValue::Float(self.us_per_receipt),
        );
        JsonValue::Object(map)
    }
}

pub fn build_adapter_timing_json(
    manifest: &TwoConsumerManifest,
    clock_source: &str,
    platform: &str,
    contracts_parse_us: u64,
    entries: &[AdapterTimingEntry],
    boundary_controls_us: u64,
) -> JsonValue {
    let mut map = BTreeMap::new();
    map.insert(
        "schema_version".into(),
        JsonValue::String(ADAPTER_TIMING_SCHEMA.into()),
    );
    map.insert(
        "corpus_id".into(),
        JsonValue::String(manifest.corpus_id.clone()),
    );
    map.insert("envlab_repo".into(), JsonValue::String(ENVLAB_REPO.into()));
    map.insert(
        "generator_version".into(),
        JsonValue::String(PINNED_RSI_GENERATOR.into()),
    );
    map.insert(
        "clock_source".into(),
        JsonValue::String(clock_source.into()),
    );
    map.insert("platform".into(), JsonValue::String(platform.into()));
    map.insert(
        "contracts_parse_us".into(),
        JsonValue::Uint(contracts_parse_us),
    );
    map.insert(
        "boundary_controls_us".into(),
        JsonValue::Uint(boundary_controls_us),
    );
    map.insert(
        "profiles".into(),
        JsonValue::Array(entries.iter().map(AdapterTimingEntry::to_json).collect()),
    );
    JsonValue::Object(map)
}

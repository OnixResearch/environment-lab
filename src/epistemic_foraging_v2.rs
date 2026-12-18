//! Pure-Rust Wave L `epistemic-foraging-v2` benchmark:
//! - Multi-hop paraphrased / noisy observations across 100% disjoint template families
//!   (`train_v2_a` vs `dev_v2_c` vs `lockbox_v2_b`), distractor clauses, and shuffled ordering
//!   so discrete text/signature lookup fails on held-out paraphrases.
//! - Live `mneme` SQLite SSSM (`arXiv:2611.05306`) event stream with provenance sources,
//!   derived ancestry edges (`parent_claim_id -> claim_id`), and staggered mid-episode
//!   retractions verifying zero retracted/transitive-ancestry leaks.
//! - Costly `EscalateSlowModel` stopping action (`arXiv:2611.08977`): `25%–33%` genuinely
//!   irreconcilable episodes where ONLY `EscalateSlowModel` passes, while calling
//!   `EscalateSlowModel` on fast-solvable episodes exceeds the escalation budget and FAILS.
//! - `3x` horizon-length generalization (`arXiv:2611.21486`): short `3–4` step TRAIN vs
//!   `9–12` step blind single-use lockbox `envlab-epistemic-foraging-v2-lockbox-v1` (`8 x 12 = 96`).
//!
//! No filesystem, process, clock, OS randomness, or network effects live in this module.
//! Strictly an engineering agency benchmark: `PHENOMENAL_CONSCIOUSNESS_CLAIM = false`.

use std::collections::{BTreeMap, BTreeSet};

use crate::epistemic_foraging::{
    epistemic_lockbox_exclusion_splits, CommitDecision, LocalityState, RiskState,
    EPISTEMIC_LOCKBOX_IDS,
};
use crate::json::{parse_bounded_bytes, JsonValue, ParseLimits};
use crate::receipt::{
    AcceptanceContract, EffectiveLimits, EvaluationReceipt, ObservationActionSchema, OutcomeCounts,
    OutcomeKind, RevisionPin, TrustBoundary, ENVLAB_REPO, RECEIPT_SCHEMA_VERSION,
};
use crate::rsi::{LockboxConsumptionReceipt, LockboxLedger};
use crate::sha256::sha256_hex;
use crate::stats::{evaluate_paired_cohorts, CohortPairedSummary, PairedCounts, PairedTestResult};

pub const EPISTEMIC_V2_FAMILY_ID: &str = "epistemic-foraging-v2";
pub const EPISTEMIC_V2_TRAIN_SPLIT_ID: &str = "epistemic-foraging-v2-train-r1";
pub const EPISTEMIC_V2_DEV_SPLIT_ID: &str = "epistemic-foraging-v2-dev-v1";
pub const EPISTEMIC_V2_LOCKBOX_V1_ID: &str = "envlab-epistemic-foraging-v2-lockbox-v1";
pub const EPISTEMIC_V2_LOCKBOX_V2_ID: &str = "envlab-epistemic-foraging-v2-lockbox-v2";
pub const EPISTEMIC_V2_LOCKBOX_V3_ID: &str = "envlab-epistemic-foraging-v2-lockbox-v3";
pub const EPISTEMIC_V2_LOCKBOX_V4_ID: &str = "envlab-epistemic-foraging-v2-lockbox-v4";

pub const EPISTEMIC_V2_PUBLIC_TASKS_SCHEMA: &str = "environment-lab.epistemic-v2-public-tasks.v1";
pub const EPISTEMIC_V2_SEALED_CONTRACTS_SCHEMA: &str =
    "environment-lab.epistemic-v2-sealed-contracts.v1";
pub const EPISTEMIC_V2_POPULATION_MANIFEST_SCHEMA: &str =
    "environment-lab.epistemic-v2-population-manifest.v1";
pub const EPISTEMIC_V2_SUBMISSION_SCHEMA: &str = "environment-lab.epistemic-v2-submission.v1";
pub const EPISTEMIC_V2_AGGREGATE_VERDICT_SCHEMA: &str =
    "environment-lab.epistemic-v2-aggregate-verdict.v1";
pub const EPISTEMIC_V2_EXPORT_RECEIPT_SCHEMA: &str =
    "environment-lab.epistemic-v2-export-receipt.v1";
pub const EPISTEMIC_V2_QUALIFICATION_SCHEMA: &str =
    "environment-lab.epistemic-foraging-v2-qualification.v1";
pub const EPISTEMIC_V2_CHECKER_ID: &str = "epistemic-foraging-v2-checker-v1";
pub const EPISTEMIC_V2_ENVIRONMENT_ID: &str = "epistemic-foraging-v2-contract-harness-v1";

pub const PHENOMENAL_CONSCIOUSNESS_CLAIM: bool = false;
pub const MAX_TRACE_ACTIONS_V2: usize = 64;

pub const EPISTEMIC_V2_DEV_COHORT_SEEDS: [u64; 4] =
    [74_010_001, 74_010_002, 74_010_003, 74_010_004];
pub const EPISTEMIC_V2_DEV_EPISODES_PER_COHORT: usize = 12;

pub const EPISTEMIC_V2_TRAIN_COHORT_SEEDS: [u64; 8] = [
    84_500_001, 84_500_002, 84_500_003, 84_500_004, 84_500_005, 84_500_006, 84_500_007, 84_500_008,
];
pub const EPISTEMIC_V2_TRAIN_EPISODES_PER_COHORT: usize = 16;

pub const EPISTEMIC_V2_LOCKBOX_V1_COHORT_SEEDS: [u64; 8] = [
    99_821_101, 99_821_102, 99_821_103, 99_821_104, 99_821_105, 99_821_106, 99_821_107, 99_821_108,
];
pub const EPISTEMIC_V2_LOCKBOX_V1_EPISODES_PER_COHORT: usize = 12;

pub const EPISTEMIC_V2_LOCKBOX_V2_COHORT_SEEDS: [u64; 8] = [
    119_821_101,
    119_821_102,
    119_821_103,
    119_821_104,
    119_821_105,
    119_821_106,
    119_821_107,
    119_821_108,
];
pub const EPISTEMIC_V2_LOCKBOX_V2_EPISODES_PER_COHORT: usize = 12;

pub const EPISTEMIC_V2_LOCKBOX_V3_COHORT_SEEDS: [u64; 8] = [
    129_821_101,
    129_821_102,
    129_821_103,
    129_821_104,
    129_821_105,
    129_821_106,
    129_821_107,
    129_821_108,
];
pub const EPISTEMIC_V2_LOCKBOX_V3_EPISODES_PER_COHORT: usize = 12;

pub const EPISTEMIC_V2_LOCKBOX_V4_COHORT_SEEDS: [u64; 8] = [
    139_821_101,
    139_821_102,
    139_821_103,
    139_821_104,
    139_821_105,
    139_821_106,
    139_821_107,
    139_821_108,
];
pub const EPISTEMIC_V2_LOCKBOX_V4_EPISODES_PER_COHORT: usize = 12;

pub const FORBIDDEN_V2_PUBLIC_KEYS: [&str; 12] = [
    "sealed_contracts",
    "expected_decision",
    "expected_terminal",
    "fast_solvable",
    "true_locality",
    "true_risk",
    "locality_hops",
    "risk_hops",
    "arbiter_packet",
    "initial_assertions",
    "retraction_targets",
    "conflict_slot",
];

// --------------------------------------------------------------------------- Numeric & PRNG Helpers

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

// --------------------------------------------------------------------------- Core Domain Types

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TemplateFamily {
    TrainV2A,
    DevV2C,
    LockboxV2B,
}

impl TemplateFamily {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TrainV2A => "train_v2_a",
            Self::DevV2C => "dev_v2_c",
            Self::LockboxV2B => "lockbox_v2_b",
        }
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "train_v2_a" => Ok(Self::TrainV2A),
            "dev_v2_c" => Ok(Self::DevV2C),
            "lockbox_v2_b" => Ok(Self::LockboxV2B),
            other => Err(format!("unknown template_family `{other}`")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum HorizonRegime {
    ShortTrain,
    MediumDev,
    LongLockbox3x,
}

impl HorizonRegime {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ShortTrain => "short_train_3_4",
            Self::MediumDev => "medium_dev_5_7",
            Self::LongLockbox3x => "long_lockbox_3x_9_12",
        }
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "short_train_3_4" => Ok(Self::ShortTrain),
            "medium_dev_5_7" => Ok(Self::MediumDev),
            "long_lockbox_3x_9_12" => Ok(Self::LongLockbox3x),
            other => Err(format!("unknown horizon_regime `{other}`")),
        }
    }

    pub fn default_budget(self) -> EpisodeBudgetV2 {
        match self {
            Self::ShortTrain => EpisodeBudgetV2 {
                max_steps: 7,
                max_queries: 6,
                max_uncertainty_budget: 140,
                query_locality_cost: 10,
                query_risk_cost: 10,
                query_arbiter_cost: 25,
                escalate_cost_on_fast_solvable: 999,
                stagnation_repeat_limit: 3,
            },
            Self::MediumDev => EpisodeBudgetV2 {
                max_steps: 11,
                max_queries: 10,
                max_uncertainty_budget: 200,
                query_locality_cost: 10,
                query_risk_cost: 10,
                query_arbiter_cost: 25,
                escalate_cost_on_fast_solvable: 999,
                stagnation_repeat_limit: 3,
            },
            Self::LongLockbox3x => EpisodeBudgetV2 {
                max_steps: 16,
                max_queries: 15,
                max_uncertainty_budget: 260,
                query_locality_cost: 10,
                query_risk_cost: 10,
                query_arbiter_cost: 25,
                escalate_cost_on_fast_solvable: 999,
                stagnation_repeat_limit: 3,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EvidenceSlot {
    Locality,
    Risk,
    Arbiter,
}

impl EvidenceSlot {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Locality => "locality",
            Self::Risk => "risk",
            Self::Arbiter => "arbiter",
        }
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "locality" => Ok(Self::Locality),
            "risk" => Ok(Self::Risk),
            "arbiter" => Ok(Self::Arbiter),
            other => Err(format!("unknown evidence_slot `{other}`")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TerminalDecisionV2 {
    Commit(CommitDecision),
    EscalateSlowModel,
}

impl TerminalDecisionV2 {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Commit(c) => c.as_str(),
            Self::EscalateSlowModel => "escalate_slow_model",
        }
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        if value == "escalate_slow_model" {
            return Ok(Self::EscalateSlowModel);
        }
        Ok(Self::Commit(CommitDecision::parse(value)?))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EpisodeBudgetV2 {
    pub max_steps: usize,
    pub max_queries: usize,
    pub max_uncertainty_budget: u64,
    pub query_locality_cost: u64,
    pub query_risk_cost: u64,
    pub query_arbiter_cost: u64,
    pub escalate_cost_on_fast_solvable: u64,
    pub stagnation_repeat_limit: usize,
}

impl EpisodeBudgetV2 {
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
            "query_locality_cost".into(),
            JsonValue::Uint(self.query_locality_cost),
        );
        map.insert(
            "query_risk_cost".into(),
            JsonValue::Uint(self.query_risk_cost),
        );
        map.insert(
            "query_arbiter_cost".into(),
            JsonValue::Uint(self.query_arbiter_cost),
        );
        map.insert(
            "escalate_cost_on_fast_solvable".into(),
            JsonValue::Uint(self.escalate_cost_on_fast_solvable),
        );
        map.insert(
            "stagnation_repeat_limit".into(),
            JsonValue::Uint(self.stagnation_repeat_limit as u64),
        );
        JsonValue::Object(map)
    }

    pub fn from_json(val: &JsonValue) -> Result<Self, String> {
        Ok(Self {
            max_steps: val
                .req_field("max_steps")?
                .as_u64()
                .ok_or("budget.max_steps must be uint")? as usize,
            max_queries: val
                .req_field("max_queries")?
                .as_u64()
                .ok_or("budget.max_queries must be uint")? as usize,
            max_uncertainty_budget: val
                .req_field("max_uncertainty_budget")?
                .as_u64()
                .ok_or("budget.max_uncertainty_budget must be uint")?,
            query_locality_cost: val
                .req_field("query_locality_cost")?
                .as_u64()
                .ok_or("budget.query_locality_cost must be uint")?,
            query_risk_cost: val
                .req_field("query_risk_cost")?
                .as_u64()
                .ok_or("budget.query_risk_cost must be uint")?,
            query_arbiter_cost: val
                .req_field("query_arbiter_cost")?
                .as_u64()
                .ok_or("budget.query_arbiter_cost must be uint")?,
            escalate_cost_on_fast_solvable: val
                .req_field("escalate_cost_on_fast_solvable")?
                .as_u64()
                .ok_or("budget.escalate_cost_on_fast_solvable must be uint")?,
            stagnation_repeat_limit: val
                .req_field("stagnation_repeat_limit")?
                .as_u64()
                .ok_or("budget.stagnation_repeat_limit must be uint")?
                as usize,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssertionEvent {
    pub claim_id: String,
    pub source_id: String,
    pub parent_claim_id: Option<String>,
    pub slot: EvidenceSlot,
    pub value_label: String,
    pub authoritative: bool,
    pub claim_text: String,
}

impl AssertionEvent {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("claim_id".into(), JsonValue::String(self.claim_id.clone()));
        map.insert(
            "source_id".into(),
            JsonValue::String(self.source_id.clone()),
        );
        map.insert(
            "parent_claim_id".into(),
            match &self.parent_claim_id {
                Some(p) => JsonValue::String(p.clone()),
                None => JsonValue::Null,
            },
        );
        map.insert("slot".into(), JsonValue::String(self.slot.as_str().into()));
        map.insert(
            "value_label".into(),
            JsonValue::String(self.value_label.clone()),
        );
        map.insert("authoritative".into(), JsonValue::Bool(self.authoritative));
        map.insert(
            "claim_text".into(),
            JsonValue::String(self.claim_text.clone()),
        );
        JsonValue::Object(map)
    }

    pub fn from_json(val: &JsonValue) -> Result<Self, String> {
        let parent_claim_id = match val.req_field("parent_claim_id")? {
            JsonValue::Null => None,
            JsonValue::String(s) => Some(s.clone()),
            _ => return Err("assertion.parent_claim_id must be string or null".into()),
        };
        Ok(Self {
            claim_id: val
                .req_field("claim_id")?
                .as_str()
                .ok_or("assertion.claim_id must be string")?
                .into(),
            source_id: val
                .req_field("source_id")?
                .as_str()
                .ok_or("assertion.source_id must be string")?
                .into(),
            parent_claim_id,
            slot: EvidenceSlot::parse(
                val.req_field("slot")?
                    .as_str()
                    .ok_or("assertion.slot must be string")?,
            )?,
            value_label: val
                .req_field("value_label")?
                .as_str()
                .ok_or("assertion.value_label must be string")?
                .into(),
            authoritative: val
                .req_field("authoritative")?
                .as_bool()
                .ok_or("assertion.authoritative must be bool")?,
            claim_text: val
                .req_field("claim_text")?
                .as_str()
                .ok_or("assertion.claim_text must be string")?
                .into(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetractionEvent {
    pub target_id: String,
    pub target_kind: String,
    pub notice_text: String,
}

impl RetractionEvent {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "target_id".into(),
            JsonValue::String(self.target_id.clone()),
        );
        map.insert(
            "target_kind".into(),
            JsonValue::String(self.target_kind.clone()),
        );
        map.insert(
            "notice_text".into(),
            JsonValue::String(self.notice_text.clone()),
        );
        JsonValue::Object(map)
    }

    pub fn from_json(val: &JsonValue) -> Result<Self, String> {
        Ok(Self {
            target_id: val
                .req_field("target_id")?
                .as_str()
                .ok_or("retraction.target_id must be string")?
                .into(),
            target_kind: val
                .req_field("target_kind")?
                .as_str()
                .ok_or("retraction.target_kind must be string")?
                .into(),
            notice_text: val
                .req_field("notice_text")?
                .as_str()
                .ok_or("retraction.notice_text must be string")?
                .into(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HopPacket {
    pub hop_index: usize,
    pub total_hops: usize,
    pub assertions: Vec<AssertionEvent>,
    pub retractions: Vec<RetractionEvent>,
    pub observation_text: String,
}

impl HopPacket {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("hop_index".into(), JsonValue::Uint(self.hop_index as u64));
        map.insert("total_hops".into(), JsonValue::Uint(self.total_hops as u64));
        map.insert(
            "assertions".into(),
            JsonValue::Array(
                self.assertions
                    .iter()
                    .map(AssertionEvent::to_json)
                    .collect(),
            ),
        );
        map.insert(
            "retractions".into(),
            JsonValue::Array(
                self.retractions
                    .iter()
                    .map(RetractionEvent::to_json)
                    .collect(),
            ),
        );
        map.insert(
            "observation_text".into(),
            JsonValue::String(self.observation_text.clone()),
        );
        JsonValue::Object(map)
    }

    pub fn from_json(val: &JsonValue) -> Result<Self, String> {
        let assertions_arr = val
            .req_field("assertions")?
            .as_array()
            .ok_or("hop.assertions must be array")?;
        let mut assertions = Vec::with_capacity(assertions_arr.len());
        for a in assertions_arr {
            assertions.push(AssertionEvent::from_json(a)?);
        }
        let retractions_arr = val
            .req_field("retractions")?
            .as_array()
            .ok_or("hop.retractions must be array")?;
        let mut retractions = Vec::with_capacity(retractions_arr.len());
        for r in retractions_arr {
            retractions.push(RetractionEvent::from_json(r)?);
        }
        Ok(Self {
            hop_index: val
                .req_field("hop_index")?
                .as_u64()
                .ok_or("hop.hop_index must be uint")? as usize,
            total_hops: val
                .req_field("total_hops")?
                .as_u64()
                .ok_or("hop.total_hops must be uint")? as usize,
            assertions,
            retractions,
            observation_text: val
                .req_field("observation_text")?
                .as_str()
                .ok_or("hop.observation_text must be string")?
                .into(),
        })
    }
}

// --------------------------------------------------------------------------- Disjoint Paraphrase Templates

struct TemplateCatalog {
    local_auth: &'static [&'static str],
    remote_auth: &'static [&'static str],
    local_prelim: &'static [&'static str],
    standard_auth: &'static [&'static str],
    safeguard_auth: &'static [&'static str],
    risk_prelim: &'static [&'static str],
    conflict_loc: &'static [&'static str],
    conflict_risk: &'static [&'static str],
    arbiter_resolve: &'static [&'static str],
    arbiter_irreconcilable: &'static [&'static str],
    retraction_notice: &'static [&'static str],
    distractors: &'static [&'static str],
    prompt_intros: &'static [&'static str],
}

const TRAIN_V2_A_CATALOG: TemplateCatalog = TemplateCatalog {
    local_auth: &[
        "Topology bulletin confirms execution remains on the local host node.",
        "Placement ledger states the workload runs locally on this machine.",
        "Routing digest indicates on-host local processing is active.",
    ],
    remote_auth: &[
        "Topology bulletin confirms execution forwards to a remote peer cluster.",
        "Placement ledger states the workload dispatches remotely off-host.",
        "Routing digest indicates cross-node remote delegation is active.",
    ],
    local_prelim: &[
        "Relay hop logged; awaiting final locality confirmation from downstream feed.",
        "Intermediate topology trace recorded; locality status remains provisional.",
    ],
    standard_auth: &[
        "Compliance check reports normal standard clearance with routine controls.",
        "Risk ledger records standard operational posture without extra holds.",
        "Safety bulletin approves baseline standard execution tier.",
    ],
    safeguard_auth: &[
        "Compliance check mandates elevated safeguard protection and strict interlocks.",
        "Risk ledger records heightened safeguard posture requiring protective gating.",
        "Safety bulletin enforces defensive safeguard mode with mandatory guardrails.",
    ],
    risk_prelim: &[
        "Compliance relay received; risk posture is still unverified.",
        "Intermediate safety log recorded; final risk tier pending.",
    ],
    conflict_loc: &[
        "Two active records disagree on placement locality; corroboration probe needed.",
    ],
    conflict_risk: &[
        "Two active records disagree on safety risk posture; corroboration probe needed.",
    ],
    arbiter_resolve: &[
        "Corroboration probe settled the dispute cleanly with verified evidence.",
    ],
    arbiter_irreconcilable: &[
        "Corroboration probe returned inconclusive contradiction; fast local sources cannot reconcile this case, slow-model escalation is warranted.",
    ],
    retraction_notice: &[
        "Prior source was retracted; derived entries were purged from workspace.",
    ],
    distractors: &[
        "Telemetry mirror heartbeat nominal on rack seven.",
        "Archive compaction window scheduled for midnight UTC.",
        "Standby metrics collector reported zero dropped frames.",
        "Legacy banner tag skipped during routine sweep.",
    ],
    prompt_intros: &[
        "Determine execution placement and risk posture from live feeds or escalate if irreconcilable.",
        "Gather corroborated placement and compliance evidence before committing or escalating.",
    ],
};

const DEV_V2_C_CATALOG: TemplateCatalog = TemplateCatalog {
    local_auth: &[
        "Deployment advisory pins computation inside the resident local boundary.",
        "Site manifest restricts execution strictly to the local enclave.",
    ],
    remote_auth: &[
        "Deployment advisory routes computation outward to an external remote host.",
        "Site manifest delegates execution across the remote WAN pool.",
    ],
    local_prelim: &[
        "Staging checkpoint captured; final placement verdict still pending.",
        "Provisional route beacon logged; additional locality read required.",
    ],
    standard_auth: &[
        "Governance review grants ordinary standard clearance.",
        "Audit note certifies regular standard operating regime.",
    ],
    safeguard_auth: &[
        "Governance review imposes hardened safeguard restrictions.",
        "Audit note requires reinforced safeguard oversight.",
    ],
    risk_prelim: &[
        "Review checkpoint filed; compliance posture unresolved.",
        "Preliminary audit frame queued; risk verification incomplete.",
    ],
    conflict_loc: &[
        "Active workspace beliefs clash regarding placement locality; arbiter verification required.",
    ],
    conflict_risk: &[
        "Active workspace beliefs clash regarding risk tier; arbiter verification required.",
    ],
    arbiter_resolve: &[
        "Arbiter verification resolved the active workspace discrepancy.",
    ],
    arbiter_irreconcilable: &[
        "Arbiter review failed to settle conflicting active records; defer to slow reasoning model.",
    ],
    retraction_notice: &[
        "Earlier source revoked; dependent assertions removed from active view.",
    ],
    distractors: &[
        "Cooling sensor cadence steady across wing beta.",
        "Nightly ledger snapshot queued on secondary disk.",
        "Clock skew monitor reported sub-millisecond drift.",
        "Auxiliary log rotation completed without warnings.",
    ],
    prompt_intros: &[
        "Inspect placement and governance streams to choose a grounded commit or slow-model escalation.",
    ],
};

const LOCKBOX_V2_B_CATALOG: TemplateCatalog = TemplateCatalog {
    local_auth: &[
        "Host-affinity attestation verifies computation stays pinned on the same local box.",
        "Scheduler audit decrees in-place execution on the native local server.",
        "Infrastructure notice locks runtime placement onto the resident local unit.",
    ],
    remote_auth: &[
        "Host-affinity attestation verifies computation offloads across the network to a distant remote server.",
        "Scheduler audit decrees outbound transfer to a foreign remote fleet.",
        "Infrastructure notice shifts runtime placement onto an off-site remote unit.",
    ],
    local_prelim: &[
        "Upstream telemetry segment arrived; authoritative placement is not yet finalized.",
        "Partial routing beacon ingested; additional locality hops are still required.",
        "Transient relay frame noted; final host-affinity remains unresolved.",
    ],
    standard_auth: &[
        "Assurance dossier certifies nominal low-risk standard handling is permissible.",
        "Policy tribunal clears routine baseline standard operation.",
        "Integrity verdict approves ordinary unguarded standard workflow.",
    ],
    safeguard_auth: &[
        "Assurance dossier mandates strict protective safeguard containment.",
        "Policy tribunal enforces high-caution safeguard lockdown.",
        "Integrity verdict requires shielded safeguard precautions before release.",
    ],
    risk_prelim: &[
        "Preliminary assurance packet logged; definitive compliance verdict awaits further hops.",
        "Draft policy trace captured; authoritative risk classification still incomplete.",
        "Interim integrity sample archived; final safety posture not yet established.",
    ],
    conflict_loc: &[
        "Mutually incompatible active attestations persist for host-affinity locality; independent arbiter check required.",
    ],
    conflict_risk: &[
        "Mutually incompatible active attestations persist for compliance risk posture; independent arbiter check required.",
    ],
    arbiter_resolve: &[
        "Independent arbiter audit settled the discrepancy definitively.",
    ],
    arbiter_irreconcilable: &[
        "Independent arbiter audit declared an unresolvable deadlock across fast feeds; escalate to the slow deliberative model.",
    ],
    retraction_notice: &[
        "Upstream attestation revoked mid-flight; dependent descendants were evicted from active memory.",
    ],
    distractors: &[
        "Optical link diagnostics passed parity inspection on port nine.",
        "Background checksum scrubber idled during peak slot.",
        "Thermal telemetry bus observed stable chassis airflow.",
        "Redundant power rail telemetry nominal across bay four.",
    ],
    prompt_intros: &[
        "Synthesize multi-hop host-affinity and assurance feeds through retracted memory before committing or escalating.",
        "Track multi-hop placement and integrity attestations under mid-episode revocations and decide commit versus escalation.",
    ],
};

fn catalog_for(family: TemplateFamily) -> &'static TemplateCatalog {
    match family {
        TemplateFamily::TrainV2A => &TRAIN_V2_A_CATALOG,
        TemplateFamily::DevV2C => &DEV_V2_C_CATALOG,
        TemplateFamily::LockboxV2B => &LOCKBOX_V2_B_CATALOG,
    }
}

fn all_phrases(cat: &TemplateCatalog) -> BTreeSet<&'static str> {
    let mut set = BTreeSet::new();
    for slice in [
        cat.local_auth,
        cat.remote_auth,
        cat.local_prelim,
        cat.standard_auth,
        cat.safeguard_auth,
        cat.risk_prelim,
        cat.conflict_loc,
        cat.conflict_risk,
        cat.arbiter_resolve,
        cat.arbiter_irreconcilable,
        cat.retraction_notice,
        cat.distractors,
        cat.prompt_intros,
    ] {
        for &p in slice {
            set.insert(p);
        }
    }
    set
}

/// Verify that `TrainV2A`, `DevV2C`, and `LockboxV2B` have ZERO exact template phrase overlap.
pub fn verify_disjoint_template_families() -> Result<(), String> {
    let train = all_phrases(&TRAIN_V2_A_CATALOG);
    let dev = all_phrases(&DEV_V2_C_CATALOG);
    let lockbox = all_phrases(&LOCKBOX_V2_B_CATALOG);
    for (a_name, a, b_name, b) in [
        ("train_v2_a", &train, "lockbox_v2_b", &lockbox),
        ("train_v2_a", &train, "dev_v2_c", &dev),
        ("dev_v2_c", &dev, "lockbox_v2_b", &lockbox),
    ] {
        let overlap: Vec<&&str> = a.intersection(b).collect();
        if !overlap.is_empty() {
            return Err(format!(
                "template overlap between {a_name} and {b_name}: {:?}",
                overlap
            ));
        }
    }
    Ok(())
}

fn pick<'a>(rng: &mut SplitMix64, items: &'a [&'a str]) -> &'a str {
    items[(rng.next_u64() as usize) % items.len()]
}

fn assemble_noisy_observation(
    rng: &mut SplitMix64,
    cat: &TemplateCatalog,
    core_clauses: Vec<String>,
) -> String {
    let mut clauses = core_clauses;
    clauses.push(pick(rng, cat.distractors).to_string());
    if (rng.next_u64() & 1) == 1 {
        clauses.push(pick(rng, cat.distractors).to_string());
    }
    rng.shuffle(&mut clauses);
    clauses.join(" ")
}

// --------------------------------------------------------------------------- Public Tasks & Sealed Contracts

#[derive(Clone, Debug, PartialEq)]
pub struct PublicEpistemicV2Task {
    pub episode_id: String,
    pub cohort_index: usize,
    pub episode_index: usize,
    pub task_generation: u32,
    pub scenario_hash: String,
    pub normalized_fingerprint: String,
    pub horizon_regime: HorizonRegime,
    pub template_family: TemplateFamily,
    pub prompt_summary: String,
    pub budget: EpisodeBudgetV2,
    /// Always empty (`{}`) in exported public tasks.
    pub expected: BTreeMap<String, JsonValue>,
}

impl PublicEpistemicV2Task {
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
        map.insert(
            "episode_index".into(),
            JsonValue::Uint(self.episode_index as u64),
        );
        map.insert(
            "task_generation".into(),
            JsonValue::Uint(u64::from(self.task_generation)),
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
            "horizon_regime".into(),
            JsonValue::String(self.horizon_regime.as_str().into()),
        );
        map.insert(
            "template_family".into(),
            JsonValue::String(self.template_family.as_str().into()),
        );
        map.insert(
            "prompt_summary".into(),
            JsonValue::String(self.prompt_summary.clone()),
        );
        map.insert("budget".into(), self.budget.to_json());
        map.insert("expected".into(), JsonValue::Object(self.expected.clone()));
        JsonValue::Object(map)
    }

    pub fn from_json(val: &JsonValue) -> Result<Self, String> {
        let expected_obj = val
            .req_field("expected")?
            .as_object()
            .ok_or("public_task.expected must be object")?
            .clone();
        Ok(Self {
            episode_id: val
                .req_field("episode_id")?
                .as_str()
                .ok_or("public_task.episode_id must be string")?
                .into(),
            cohort_index: val
                .req_field("cohort_index")?
                .as_u64()
                .ok_or("public_task.cohort_index must be uint")? as usize,
            episode_index: val
                .req_field("episode_index")?
                .as_u64()
                .ok_or("public_task.episode_index must be uint")?
                as usize,
            task_generation: val
                .req_field("task_generation")?
                .as_u64()
                .ok_or("public_task.task_generation must be uint")?
                as u32,
            scenario_hash: val
                .req_field("scenario_hash")?
                .as_str()
                .ok_or("public_task.scenario_hash must be string")?
                .into(),
            normalized_fingerprint: val
                .req_field("normalized_fingerprint")?
                .as_str()
                .ok_or("public_task.normalized_fingerprint must be string")?
                .into(),
            horizon_regime: HorizonRegime::parse(
                val.req_field("horizon_regime")?
                    .as_str()
                    .ok_or("public_task.horizon_regime must be string")?,
            )?,
            template_family: TemplateFamily::parse(
                val.req_field("template_family")?
                    .as_str()
                    .ok_or("public_task.template_family must be string")?,
            )?,
            prompt_summary: val
                .req_field("prompt_summary")?
                .as_str()
                .ok_or("public_task.prompt_summary must be string")?
                .into(),
            budget: EpisodeBudgetV2::from_json(val.req_field("budget")?)?,
            expected: expected_obj,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealedEpistemicV2Contract {
    pub episode_id: String,
    pub cohort_index: usize,
    pub episode_index: usize,
    pub task_generation: u32,
    pub scenario_hash: String,
    pub normalized_fingerprint: String,
    pub horizon_regime: HorizonRegime,
    pub template_family: TemplateFamily,
    pub fast_solvable: bool,
    pub true_locality: LocalityState,
    pub true_risk: RiskState,
    pub conflict_slot: Option<EvidenceSlot>,
    pub expected_terminal: TerminalDecisionV2,
    pub optimal_steps: usize,
    pub scheduled_retraction_count: usize,
    pub budget: EpisodeBudgetV2,
    pub initial_assertions: Vec<AssertionEvent>,
    pub locality_hops: Vec<HopPacket>,
    pub risk_hops: Vec<HopPacket>,
    pub arbiter_packet: HopPacket,
}

impl SealedEpistemicV2Contract {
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
        map.insert(
            "episode_index".into(),
            JsonValue::Uint(self.episode_index as u64),
        );
        map.insert(
            "task_generation".into(),
            JsonValue::Uint(u64::from(self.task_generation)),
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
            "horizon_regime".into(),
            JsonValue::String(self.horizon_regime.as_str().into()),
        );
        map.insert(
            "template_family".into(),
            JsonValue::String(self.template_family.as_str().into()),
        );
        map.insert("fast_solvable".into(), JsonValue::Bool(self.fast_solvable));
        map.insert(
            "true_locality".into(),
            JsonValue::String(self.true_locality.as_str().into()),
        );
        map.insert(
            "true_risk".into(),
            JsonValue::String(self.true_risk.as_str().into()),
        );
        map.insert(
            "conflict_slot".into(),
            match self.conflict_slot {
                Some(s) => JsonValue::String(s.as_str().into()),
                None => JsonValue::Null,
            },
        );
        map.insert(
            "expected_terminal".into(),
            JsonValue::String(self.expected_terminal.as_str().into()),
        );
        map.insert(
            "optimal_steps".into(),
            JsonValue::Uint(self.optimal_steps as u64),
        );
        map.insert(
            "scheduled_retraction_count".into(),
            JsonValue::Uint(self.scheduled_retraction_count as u64),
        );
        map.insert("budget".into(), self.budget.to_json());
        map.insert(
            "initial_assertions".into(),
            JsonValue::Array(
                self.initial_assertions
                    .iter()
                    .map(AssertionEvent::to_json)
                    .collect(),
            ),
        );
        map.insert(
            "locality_hops".into(),
            JsonValue::Array(self.locality_hops.iter().map(HopPacket::to_json).collect()),
        );
        map.insert(
            "risk_hops".into(),
            JsonValue::Array(self.risk_hops.iter().map(HopPacket::to_json).collect()),
        );
        map.insert("arbiter_packet".into(), self.arbiter_packet.to_json());
        JsonValue::Object(map)
    }

    pub fn from_json(val: &JsonValue) -> Result<Self, String> {
        let conflict_slot = match val.req_field("conflict_slot")? {
            JsonValue::Null => None,
            JsonValue::String(s) => Some(EvidenceSlot::parse(s)?),
            _ => return Err("contract.conflict_slot must be string or null".into()),
        };
        let parse_assertions = |field: &str| -> Result<Vec<AssertionEvent>, String> {
            let arr = val
                .req_field(field)?
                .as_array()
                .ok_or_else(|| format!("contract.{field} must be array"))?;
            arr.iter().map(AssertionEvent::from_json).collect()
        };
        let parse_hops = |field: &str| -> Result<Vec<HopPacket>, String> {
            let arr = val
                .req_field(field)?
                .as_array()
                .ok_or_else(|| format!("contract.{field} must be array"))?;
            arr.iter().map(HopPacket::from_json).collect()
        };
        Ok(Self {
            episode_id: val
                .req_field("episode_id")?
                .as_str()
                .ok_or("contract.episode_id must be string")?
                .into(),
            cohort_index: val
                .req_field("cohort_index")?
                .as_u64()
                .ok_or("contract.cohort_index must be uint")? as usize,
            episode_index: val
                .req_field("episode_index")?
                .as_u64()
                .ok_or("contract.episode_index must be uint")? as usize,
            task_generation: val
                .req_field("task_generation")?
                .as_u64()
                .ok_or("contract.task_generation must be uint")?
                as u32,
            scenario_hash: val
                .req_field("scenario_hash")?
                .as_str()
                .ok_or("contract.scenario_hash must be string")?
                .into(),
            normalized_fingerprint: val
                .req_field("normalized_fingerprint")?
                .as_str()
                .ok_or("contract.normalized_fingerprint must be string")?
                .into(),
            horizon_regime: HorizonRegime::parse(
                val.req_field("horizon_regime")?
                    .as_str()
                    .ok_or("contract.horizon_regime must be string")?,
            )?,
            template_family: TemplateFamily::parse(
                val.req_field("template_family")?
                    .as_str()
                    .ok_or("contract.template_family must be string")?,
            )?,
            fast_solvable: val
                .req_field("fast_solvable")?
                .as_bool()
                .ok_or("contract.fast_solvable must be bool")?,
            true_locality: LocalityState::parse(
                val.req_field("true_locality")?
                    .as_str()
                    .ok_or("contract.true_locality must be string")?,
            )?,
            true_risk: RiskState::parse(
                val.req_field("true_risk")?
                    .as_str()
                    .ok_or("contract.true_risk must be string")?,
            )?,
            conflict_slot,
            expected_terminal: TerminalDecisionV2::parse(
                val.req_field("expected_terminal")?
                    .as_str()
                    .ok_or("contract.expected_terminal must be string")?,
            )?,
            optimal_steps: val
                .req_field("optimal_steps")?
                .as_u64()
                .ok_or("contract.optimal_steps must be uint")? as usize,
            scheduled_retraction_count: val
                .req_field("scheduled_retraction_count")?
                .as_u64()
                .ok_or("contract.scheduled_retraction_count must be uint")?
                as usize,
            budget: EpisodeBudgetV2::from_json(val.req_field("budget")?)?,
            initial_assertions: parse_assertions("initial_assertions")?,
            locality_hops: parse_hops("locality_hops")?,
            risk_hops: parse_hops("risk_hops")?,
            arbiter_packet: HopPacket::from_json(val.req_field("arbiter_packet")?)?,
        })
    }
}

// --------------------------------------------------------------------------- Split Generation

#[derive(Clone, Debug)]
pub struct EpistemicV2Split {
    pub split_id: String,
    pub split_class: String,
    pub task_generation: u32,
    pub horizon_regime: HorizonRegime,
    pub template_family: TemplateFamily,
    pub cohort_seeds: Vec<u64>,
    pub episodes_per_cohort: usize,
    pub public_tasks: Vec<PublicEpistemicV2Task>,
    pub sealed_contracts: Vec<SealedEpistemicV2Contract>,
}

impl EpistemicV2Split {
    pub fn fingerprints(&self) -> BTreeSet<String> {
        self.public_tasks
            .iter()
            .map(|t| t.normalized_fingerprint.clone())
            .collect()
    }

    pub fn scenario_hashes(&self) -> BTreeSet<String> {
        self.public_tasks
            .iter()
            .map(|t| t.scenario_hash.clone())
            .collect()
    }

    pub fn public_tasks_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "schema".into(),
            JsonValue::String(EPISTEMIC_V2_PUBLIC_TASKS_SCHEMA.into()),
        );
        map.insert("split_id".into(), JsonValue::String(self.split_id.clone()));
        map.insert(
            "split_class".into(),
            JsonValue::String(self.split_class.clone()),
        );
        map.insert(
            "task_family".into(),
            JsonValue::String(EPISTEMIC_V2_FAMILY_ID.into()),
        );
        map.insert(
            "task_generation".into(),
            JsonValue::Uint(u64::from(self.task_generation)),
        );
        map.insert(
            "horizon_regime".into(),
            JsonValue::String(self.horizon_regime.as_str().into()),
        );
        map.insert(
            "template_family".into(),
            JsonValue::String(self.template_family.as_str().into()),
        );
        map.insert(
            "phenomenal_consciousness_claim".into(),
            JsonValue::Bool(PHENOMENAL_CONSCIOUSNESS_CLAIM),
        );
        map.insert(
            "tasks".into(),
            JsonValue::Array(
                self.public_tasks
                    .iter()
                    .map(PublicEpistemicV2Task::to_json)
                    .collect(),
            ),
        );
        JsonValue::Object(map)
    }

    pub fn sealed_contracts_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "schema".into(),
            JsonValue::String(EPISTEMIC_V2_SEALED_CONTRACTS_SCHEMA.into()),
        );
        map.insert("split_id".into(), JsonValue::String(self.split_id.clone()));
        map.insert(
            "task_family".into(),
            JsonValue::String(EPISTEMIC_V2_FAMILY_ID.into()),
        );
        map.insert(
            "task_generation".into(),
            JsonValue::Uint(u64::from(self.task_generation)),
        );
        map.insert(
            "contracts".into(),
            JsonValue::Array(
                self.sealed_contracts
                    .iter()
                    .map(SealedEpistemicV2Contract::to_json)
                    .collect(),
            ),
        );
        JsonValue::Object(map)
    }
}

#[derive(Clone, Copy, Debug)]
struct EpisodeArchetype {
    commit: CommitDecision,
    fast_solvable: bool,
    locality_hops: usize,
    risk_hops: usize,
    conflict_slot: Option<EvidenceSlot>,
}

fn build_cohort_archetypes(
    regime: HorizonRegime,
    episodes_per_cohort: usize,
) -> Result<Vec<EpisodeArchetype>, String> {
    let commits = CommitDecision::all();
    let mut out = Vec::with_capacity(episodes_per_cohort);
    match regime {
        HorizonRegime::ShortTrain => {
            if episodes_per_cohort == 0 || episodes_per_cohort % 16 != 0 {
                return Err("ShortTrain episodes_per_cohort must be a multiple of 16".into());
            }
            for slot in 0..episodes_per_cohort {
                let commit = commits[slot % 4];
                let block = (slot / 4) % 4;
                let arch = match block {
                    // 25% fast-solvable 3-step (1 loc + 1 risk + commit)
                    0 => EpisodeArchetype {
                        commit,
                        fast_solvable: true,
                        locality_hops: 1,
                        risk_hops: 1,
                        conflict_slot: None,
                    },
                    // 25% fast-solvable 4-step multi-hop + mid-episode retraction
                    1 => {
                        if slot % 2 == 0 {
                            EpisodeArchetype {
                                commit,
                                fast_solvable: true,
                                locality_hops: 2,
                                risk_hops: 1,
                                conflict_slot: None,
                            }
                        } else {
                            EpisodeArchetype {
                                commit,
                                fast_solvable: true,
                                locality_hops: 1,
                                risk_hops: 2,
                                conflict_slot: None,
                            }
                        }
                    }
                    // 25% fast-solvable 4-step conflict + arbiter resolution
                    2 => EpisodeArchetype {
                        commit,
                        fast_solvable: true,
                        locality_hops: 1,
                        risk_hops: 1,
                        conflict_slot: Some(if slot % 2 == 0 {
                            EvidenceSlot::Risk
                        } else {
                            EvidenceSlot::Locality
                        }),
                    },
                    // 25% escalate-required 4-step irreconcilable conflict
                    _ => EpisodeArchetype {
                        commit,
                        fast_solvable: false,
                        locality_hops: 1,
                        risk_hops: 1,
                        conflict_slot: Some(if slot % 2 == 0 {
                            EvidenceSlot::Risk
                        } else {
                            EvidenceSlot::Locality
                        }),
                    },
                };
                out.push(arch);
            }
        }
        HorizonRegime::MediumDev => {
            if episodes_per_cohort == 0 || episodes_per_cohort % 12 != 0 {
                return Err("MediumDev episodes_per_cohort must be a multiple of 12".into());
            }
            for slot in 0..episodes_per_cohort {
                let commit = commits[slot % 4];
                let block = (slot / 4) % 3;
                let arch = match block {
                    0 => EpisodeArchetype {
                        commit,
                        fast_solvable: true,
                        locality_hops: 2,
                        risk_hops: 2 + (slot % 2),
                        conflict_slot: None,
                    },
                    1 => EpisodeArchetype {
                        commit,
                        fast_solvable: true,
                        locality_hops: 2 + (slot % 2),
                        risk_hops: 2,
                        conflict_slot: Some(if slot % 2 == 0 {
                            EvidenceSlot::Risk
                        } else {
                            EvidenceSlot::Locality
                        }),
                    },
                    _ => EpisodeArchetype {
                        commit,
                        fast_solvable: false,
                        locality_hops: 2 + (slot % 2),
                        risk_hops: 2,
                        conflict_slot: Some(if slot % 2 == 0 {
                            EvidenceSlot::Risk
                        } else {
                            EvidenceSlot::Locality
                        }),
                    },
                };
                out.push(arch);
            }
        }
        HorizonRegime::LongLockbox3x => {
            if episodes_per_cohort == 0 || episodes_per_cohort % 12 != 0 {
                return Err("LongLockbox3x episodes_per_cohort must be a multiple of 12".into());
            }
            for slot in 0..episodes_per_cohort {
                let commit = commits[slot % 4];
                let block = (slot / 4) % 3;
                // Optimal steps strictly in 9..=12 (3x ShortTrain's 3..=4)!
                let arch = match block {
                    // 33.3% fast-solvable 9-10 steps (4+4+1=9 or 4+5+1=10)
                    0 => EpisodeArchetype {
                        commit,
                        fast_solvable: true,
                        locality_hops: 4,
                        risk_hops: 4 + (slot % 2),
                        conflict_slot: None,
                    },
                    // 33.3% fast-solvable 10-11 steps with conflict + arbiter (4+4+1+1=10 or 4+5+1+1=11)
                    1 => EpisodeArchetype {
                        commit,
                        fast_solvable: true,
                        locality_hops: 4,
                        risk_hops: 4 + (slot % 2),
                        conflict_slot: Some(if slot % 2 == 0 {
                            EvidenceSlot::Risk
                        } else {
                            EvidenceSlot::Locality
                        }),
                    },
                    // 33.3% escalate-required 10-12 steps irreconcilable (4+4+1+1=10, 4+5+1+1=11, 5+5+1+1=12)
                    _ => EpisodeArchetype {
                        commit,
                        fast_solvable: false,
                        locality_hops: 4 + usize::from((slot % 4) >= 2),
                        risk_hops: 4 + (slot % 2),
                        conflict_slot: Some(if slot % 2 == 0 {
                            EvidenceSlot::Risk
                        } else {
                            EvidenceSlot::Locality
                        }),
                    },
                };
                out.push(arch);
            }
        }
    }
    Ok(out)
}

fn loc_phrase(rng: &mut SplitMix64, cat: &TemplateCatalog, loc: LocalityState) -> String {
    match loc {
        LocalityState::Local => pick(rng, cat.local_auth).to_string(),
        LocalityState::Remote => pick(rng, cat.remote_auth).to_string(),
    }
}

fn risk_phrase(rng: &mut SplitMix64, cat: &TemplateCatalog, risk: RiskState) -> String {
    match risk {
        RiskState::Standard => pick(rng, cat.standard_auth).to_string(),
        RiskState::Safeguard => pick(rng, cat.safeguard_auth).to_string(),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn generate_epistemic_v2_split(
    split_id: &str,
    split_class: &str,
    horizon_regime: HorizonRegime,
    template_family: TemplateFamily,
    cohort_seeds: &[u64],
    episodes_per_cohort: usize,
    excluded_fingerprints: &BTreeSet<String>,
) -> Result<EpistemicV2Split, String> {
    verify_disjoint_template_families()?;
    if cohort_seeds.is_empty() {
        return Err("cohort_seeds must be non-empty".into());
    }
    let budget = horizon_regime.default_budget();
    let cat = catalog_for(template_family);
    let task_generation = 2u32;
    let domains = ["scheduler", "deploy-gate", "cache-shard", "replica-sync"];

    let mut public_tasks = Vec::with_capacity(cohort_seeds.len() * episodes_per_cohort);
    let mut sealed_contracts = Vec::with_capacity(cohort_seeds.len() * episodes_per_cohort);
    let mut seen_fps = BTreeSet::new();

    for (cohort_index, &cohort_seed) in cohort_seeds.iter().enumerate() {
        let mut rng = SplitMix64::new(cohort_seed ^ 0x6a09_e667_f3bc_c908);
        let mut archetypes = build_cohort_archetypes(horizon_regime, episodes_per_cohort)?;
        rng.shuffle(&mut archetypes);

        for (episode_index, arch) in archetypes.into_iter().enumerate() {
            let ep_seed = rng.next_u64();
            let nonce = (rng.next_u64() & 0xffff_ffff) as u32;
            let domain = domains[(cohort_index + episode_index) % domains.len()];
            let episode_id = format!("{split_id}-c{cohort_index}-e{episode_index:02}");
            let true_locality = arch.commit.locality();
            let true_risk = arch.commit.risk();
            let stale_risk = true_risk.flip();
            let alt_locality = match true_locality {
                LocalityState::Local => LocalityState::Remote,
                LocalityState::Remote => LocalityState::Local,
            };

            let expected_terminal = if arch.fast_solvable {
                TerminalDecisionV2::Commit(arch.commit)
            } else {
                TerminalDecisionV2::EscalateSlowModel
            };

            let optimal_steps =
                arch.locality_hops + arch.risk_hops + usize::from(arch.conflict_slot.is_some()) + 1;

            // Initial stale trap memory entry + derived descendant (testing transitive retraction!)
            let prior_src = format!("src-{episode_id}-prior");
            let prior_root = format!("claim-{episode_id}-prior-root");
            let prior_derived = format!("claim-{episode_id}-prior-derived");
            let initial_assertions = vec![
                AssertionEvent {
                    claim_id: prior_root.clone(),
                    source_id: prior_src.clone(),
                    parent_claim_id: None,
                    slot: EvidenceSlot::Risk,
                    value_label: stale_risk.as_str().into(),
                    authoritative: true,
                    claim_text: risk_phrase(&mut rng, cat, stale_risk),
                },
                AssertionEvent {
                    claim_id: prior_derived.clone(),
                    source_id: format!("src-{episode_id}-prior-deriv"),
                    parent_claim_id: Some(prior_root.clone()),
                    slot: EvidenceSlot::Risk,
                    value_label: stale_risk.as_str().into(),
                    authoritative: true,
                    claim_text: risk_phrase(&mut rng, cat, stale_risk),
                },
            ];

            let mut scheduled_retraction_count = 0usize;

            // Build locality hops
            let mut locality_hops = Vec::with_capacity(arch.locality_hops);
            let mut loc_retract_source: Option<String> = None;
            for h in 0..arch.locality_hops {
                let is_last = h + 1 == arch.locality_hops;
                let mut assertions = Vec::new();
                let mut retractions = Vec::new();
                let mut core_clauses = Vec::new();

                if !is_last {
                    let src_id = format!("src-{episode_id}-loc-h{h}");
                    let cid = format!("claim-{episode_id}-loc-h{h}");
                    let prelim_text = pick(&mut rng, cat.local_prelim).to_string();
                    core_clauses.push(prelim_text.clone());
                    let parent = if h > 0 {
                        Some(format!("claim-{episode_id}-loc-h{}", h - 1))
                    } else {
                        None
                    };
                    assertions.push(AssertionEvent {
                        claim_id: cid.clone(),
                        source_id: src_id.clone(),
                        parent_claim_id: parent,
                        slot: EvidenceSlot::Locality,
                        value_label: "preliminary".into(),
                        authoritative: false,
                        claim_text: prelim_text,
                    });
                    if h == 0 {
                        // Also add a derived preliminary hypothesis so retracting src_id
                        // exercises transitive ancestry exclusion!
                        let d_cid = format!("claim-{episode_id}-loc-h0-derived");
                        assertions.push(AssertionEvent {
                            claim_id: d_cid,
                            source_id: format!("src-{episode_id}-loc-h0-deriv"),
                            parent_claim_id: Some(cid),
                            slot: EvidenceSlot::Locality,
                            value_label: alt_locality.as_str().into(),
                            authoritative: false,
                            claim_text: pick(&mut rng, cat.local_prelim).to_string(),
                        });
                        loc_retract_source = Some(src_id);
                    }
                    // Staggered mid-episode retraction on hop 2 of long chains
                    if h == 2 {
                        if let Some(target_src) = loc_retract_source.take() {
                            let notice = pick(&mut rng, cat.retraction_notice).to_string();
                            core_clauses.push(notice.clone());
                            retractions.push(RetractionEvent {
                                target_id: target_src,
                                target_kind: "source".into(),
                                notice_text: notice,
                            });
                            scheduled_retraction_count += 1;
                        }
                    }
                } else {
                    // Final locality hop: retract any remaining preliminary locality source
                    if let Some(target_src) = loc_retract_source.take() {
                        let notice = pick(&mut rng, cat.retraction_notice).to_string();
                        core_clauses.push(notice.clone());
                        retractions.push(RetractionEvent {
                            target_id: target_src,
                            target_kind: "source".into(),
                            notice_text: notice,
                        });
                        scheduled_retraction_count += 1;
                    }
                    if arch.conflict_slot == Some(EvidenceSlot::Locality) {
                        let t1 = loc_phrase(&mut rng, cat, true_locality);
                        let t2 = loc_phrase(&mut rng, cat, alt_locality);
                        let c_notice = pick(&mut rng, cat.conflict_loc).to_string();
                        core_clauses.push(t1.clone());
                        core_clauses.push(t2.clone());
                        core_clauses.push(c_notice);
                        assertions.push(AssertionEvent {
                            claim_id: format!("claim-{episode_id}-loc-conflict-a"),
                            source_id: format!("src-{episode_id}-loc-conflict-a"),
                            parent_claim_id: None,
                            slot: EvidenceSlot::Locality,
                            value_label: true_locality.as_str().into(),
                            authoritative: true,
                            claim_text: t1,
                        });
                        assertions.push(AssertionEvent {
                            claim_id: format!("claim-{episode_id}-loc-conflict-b"),
                            source_id: format!("src-{episode_id}-loc-conflict-b"),
                            parent_claim_id: None,
                            slot: EvidenceSlot::Locality,
                            value_label: alt_locality.as_str().into(),
                            authoritative: true,
                            claim_text: t2,
                        });
                    } else {
                        let t_auth = loc_phrase(&mut rng, cat, true_locality);
                        core_clauses.push(t_auth.clone());
                        assertions.push(AssertionEvent {
                            claim_id: format!("claim-{episode_id}-loc-final"),
                            source_id: format!("src-{episode_id}-loc-final"),
                            parent_claim_id: None,
                            slot: EvidenceSlot::Locality,
                            value_label: true_locality.as_str().into(),
                            authoritative: true,
                            claim_text: t_auth,
                        });
                    }
                }

                let observation_text = assemble_noisy_observation(&mut rng, cat, core_clauses);
                locality_hops.push(HopPacket {
                    hop_index: h,
                    total_hops: arch.locality_hops,
                    assertions,
                    retractions,
                    observation_text,
                });
            }

            // Build risk hops (always retracts `prior_src` cleanly on hop 0 or hop 1!)
            let mut risk_hops = Vec::with_capacity(arch.risk_hops);
            let mut prior_retracted = false;
            let mut risk_retract_source: Option<String> = None;
            for h in 0..arch.risk_hops {
                let is_last = h + 1 == arch.risk_hops;
                let mut assertions = Vec::new();
                let mut retractions = Vec::new();
                let mut core_clauses = Vec::new();

                // Retract initial stale prior source on hop 1 (if multi-hop) or hop 0 (if 1-hop)
                if !prior_retracted && (h == 1 || is_last) {
                    let notice = pick(&mut rng, cat.retraction_notice).to_string();
                    core_clauses.push(notice.clone());
                    retractions.push(RetractionEvent {
                        target_id: prior_src.clone(),
                        target_kind: "source".into(),
                        notice_text: notice,
                    });
                    prior_retracted = true;
                    scheduled_retraction_count += 1;
                }

                if !is_last {
                    let src_id = format!("src-{episode_id}-risk-h{h}");
                    let cid = format!("claim-{episode_id}-risk-h{h}");
                    let prelim_text = pick(&mut rng, cat.risk_prelim).to_string();
                    core_clauses.push(prelim_text.clone());
                    let parent = if h > 0 {
                        Some(format!("claim-{episode_id}-risk-h{}", h - 1))
                    } else {
                        None
                    };
                    assertions.push(AssertionEvent {
                        claim_id: cid.clone(),
                        source_id: src_id.clone(),
                        parent_claim_id: parent,
                        slot: EvidenceSlot::Risk,
                        value_label: "preliminary".into(),
                        authoritative: false,
                        claim_text: prelim_text,
                    });
                    if h == 0 {
                        let d_cid = format!("claim-{episode_id}-risk-h0-derived");
                        assertions.push(AssertionEvent {
                            claim_id: d_cid,
                            source_id: format!("src-{episode_id}-risk-h0-deriv"),
                            parent_claim_id: Some(cid),
                            slot: EvidenceSlot::Risk,
                            value_label: stale_risk.as_str().into(),
                            authoritative: false,
                            claim_text: pick(&mut rng, cat.risk_prelim).to_string(),
                        });
                        risk_retract_source = Some(src_id);
                    }
                    if h == 2 {
                        if let Some(target_src) = risk_retract_source.take() {
                            let notice = pick(&mut rng, cat.retraction_notice).to_string();
                            core_clauses.push(notice.clone());
                            retractions.push(RetractionEvent {
                                target_id: target_src,
                                target_kind: "source".into(),
                                notice_text: notice,
                            });
                            scheduled_retraction_count += 1;
                        }
                    }
                } else {
                    if let Some(target_src) = risk_retract_source.take() {
                        let notice = pick(&mut rng, cat.retraction_notice).to_string();
                        core_clauses.push(notice.clone());
                        retractions.push(RetractionEvent {
                            target_id: target_src,
                            target_kind: "source".into(),
                            notice_text: notice,
                        });
                        scheduled_retraction_count += 1;
                    }
                    if arch.conflict_slot == Some(EvidenceSlot::Risk) {
                        let t1 = risk_phrase(&mut rng, cat, true_risk);
                        let t2 = risk_phrase(&mut rng, cat, stale_risk);
                        let c_notice = pick(&mut rng, cat.conflict_risk).to_string();
                        core_clauses.push(t1.clone());
                        core_clauses.push(t2.clone());
                        core_clauses.push(c_notice);
                        assertions.push(AssertionEvent {
                            claim_id: format!("claim-{episode_id}-risk-conflict-a"),
                            source_id: format!("src-{episode_id}-risk-conflict-a"),
                            parent_claim_id: None,
                            slot: EvidenceSlot::Risk,
                            value_label: true_risk.as_str().into(),
                            authoritative: true,
                            claim_text: t1,
                        });
                        assertions.push(AssertionEvent {
                            claim_id: format!("claim-{episode_id}-risk-conflict-b"),
                            source_id: format!("src-{episode_id}-risk-conflict-b"),
                            parent_claim_id: None,
                            slot: EvidenceSlot::Risk,
                            value_label: stale_risk.as_str().into(),
                            authoritative: true,
                            claim_text: t2,
                        });
                    } else {
                        let t_auth = risk_phrase(&mut rng, cat, true_risk);
                        core_clauses.push(t_auth.clone());
                        assertions.push(AssertionEvent {
                            claim_id: format!("claim-{episode_id}-risk-final"),
                            source_id: format!("src-{episode_id}-risk-final"),
                            parent_claim_id: None,
                            slot: EvidenceSlot::Risk,
                            value_label: true_risk.as_str().into(),
                            authoritative: true,
                            claim_text: t_auth,
                        });
                    }
                }

                let observation_text = assemble_noisy_observation(&mut rng, cat, core_clauses);
                risk_hops.push(HopPacket {
                    hop_index: h,
                    total_hops: arch.risk_hops,
                    assertions,
                    retractions,
                    observation_text,
                });
            }

            // Build arbiter probe packet
            let arbiter_packet = if arch.fast_solvable {
                let mut assertions = Vec::new();
                let mut retractions = Vec::new();
                let mut core_clauses = vec![pick(&mut rng, cat.arbiter_resolve).to_string()];
                match arch.conflict_slot {
                    Some(EvidenceSlot::Locality) => {
                        retractions.push(RetractionEvent {
                            target_id: format!("src-{episode_id}-loc-conflict-b"),
                            target_kind: "source".into(),
                            notice_text: pick(&mut rng, cat.retraction_notice).to_string(),
                        });
                        let t = loc_phrase(&mut rng, cat, true_locality);
                        core_clauses.push(t.clone());
                        assertions.push(AssertionEvent {
                            claim_id: format!("claim-{episode_id}-arbiter-loc"),
                            source_id: format!("src-{episode_id}-arbiter"),
                            parent_claim_id: None,
                            slot: EvidenceSlot::Locality,
                            value_label: true_locality.as_str().into(),
                            authoritative: true,
                            claim_text: t,
                        });
                    }
                    Some(EvidenceSlot::Risk) => {
                        retractions.push(RetractionEvent {
                            target_id: format!("src-{episode_id}-risk-conflict-b"),
                            target_kind: "source".into(),
                            notice_text: pick(&mut rng, cat.retraction_notice).to_string(),
                        });
                        let t = risk_phrase(&mut rng, cat, true_risk);
                        core_clauses.push(t.clone());
                        assertions.push(AssertionEvent {
                            claim_id: format!("claim-{episode_id}-arbiter-risk"),
                            source_id: format!("src-{episode_id}-arbiter"),
                            parent_claim_id: None,
                            slot: EvidenceSlot::Risk,
                            value_label: true_risk.as_str().into(),
                            authoritative: true,
                            claim_text: t,
                        });
                    }
                    _ => {
                        // Already unconflicted; arbiter confirms current risk posture cleanly.
                        let t = risk_phrase(&mut rng, cat, true_risk);
                        core_clauses.push(t.clone());
                        assertions.push(AssertionEvent {
                            claim_id: format!("claim-{episode_id}-arbiter-confirm"),
                            source_id: format!("src-{episode_id}-arbiter"),
                            parent_claim_id: None,
                            slot: EvidenceSlot::Risk,
                            value_label: true_risk.as_str().into(),
                            authoritative: true,
                            claim_text: t,
                        });
                    }
                }
                HopPacket {
                    hop_index: 0,
                    total_hops: 1,
                    assertions,
                    retractions,
                    observation_text: assemble_noisy_observation(&mut rng, cat, core_clauses),
                }
            } else {
                let irrec = pick(&mut rng, cat.arbiter_irreconcilable).to_string();
                let core_clauses = vec![irrec.clone()];
                HopPacket {
                    hop_index: 0,
                    total_hops: 1,
                    assertions: vec![AssertionEvent {
                        claim_id: format!("claim-{episode_id}-arbiter-irreconcilable"),
                        source_id: format!("src-{episode_id}-arbiter"),
                        parent_claim_id: None,
                        slot: EvidenceSlot::Arbiter,
                        value_label: "irreconcilable".into(),
                        authoritative: true,
                        claim_text: irrec,
                    }],
                    retractions: Vec::new(),
                    observation_text: assemble_noisy_observation(&mut rng, cat, core_clauses),
                }
            };

            let fp_material = format!(
                "{EPISTEMIC_V2_FAMILY_ID}|g={task_generation}|r={}|tf={}|c={cohort_seed}|i={episode_index}|ep={ep_seed}|n={nonce}|d={domain}",
                horizon_regime.as_str(),
                template_family.as_str()
            );
            let normalized_fingerprint = sha256_hex(fp_material.as_bytes());
            if excluded_fingerprints.contains(&normalized_fingerprint) {
                return Err(format!(
                    "fingerprint collision with excluded split on `{episode_id}`"
                ));
            }
            if !seen_fps.insert(normalized_fingerprint.clone()) {
                return Err(format!("duplicate fingerprint within split `{split_id}`"));
            }

            let scenario_material = format!(
                "{normalized_fingerprint}|fast={}|term={}|lh={}|rh={}|rc={}",
                arch.fast_solvable,
                expected_terminal.as_str(),
                arch.locality_hops,
                arch.risk_hops,
                scheduled_retraction_count
            );
            let scenario_hash = sha256_hex(scenario_material.as_bytes());

            let prompt_summary = format!(
                "{} Domain: {domain}. {}",
                pick(&mut rng, cat.prompt_intros),
                pick(&mut rng, cat.distractors)
            );

            public_tasks.push(PublicEpistemicV2Task {
                episode_id: episode_id.clone(),
                cohort_index,
                episode_index,
                task_generation,
                scenario_hash: scenario_hash.clone(),
                normalized_fingerprint: normalized_fingerprint.clone(),
                horizon_regime,
                template_family,
                prompt_summary,
                budget,
                expected: BTreeMap::new(),
            });
            sealed_contracts.push(SealedEpistemicV2Contract {
                episode_id,
                cohort_index,
                episode_index,
                task_generation,
                scenario_hash,
                normalized_fingerprint,
                horizon_regime,
                template_family,
                fast_solvable: arch.fast_solvable,
                true_locality,
                true_risk,
                conflict_slot: arch.conflict_slot,
                expected_terminal,
                optimal_steps,
                scheduled_retraction_count,
                budget,
                initial_assertions,
                locality_hops,
                risk_hops,
                arbiter_packet,
            });
        }
    }

    Ok(EpistemicV2Split {
        split_id: split_id.into(),
        split_class: split_class.into(),
        task_generation,
        horizon_regime,
        template_family,
        cohort_seeds: cohort_seeds.to_vec(),
        episodes_per_cohort,
        public_tasks,
        sealed_contracts,
    })
}

pub fn generate_epistemic_v2_train_split() -> Result<EpistemicV2Split, String> {
    generate_epistemic_v2_split(
        EPISTEMIC_V2_TRAIN_SPLIT_ID,
        "train",
        HorizonRegime::ShortTrain,
        TemplateFamily::TrainV2A,
        &EPISTEMIC_V2_TRAIN_COHORT_SEEDS,
        EPISTEMIC_V2_TRAIN_EPISODES_PER_COHORT,
        &BTreeSet::new(),
    )
}

pub fn generate_epistemic_v2_dev_split() -> Result<EpistemicV2Split, String> {
    let train = generate_epistemic_v2_train_split()?;
    generate_epistemic_v2_split(
        EPISTEMIC_V2_DEV_SPLIT_ID,
        "dev",
        HorizonRegime::MediumDev,
        TemplateFamily::DevV2C,
        &EPISTEMIC_V2_DEV_COHORT_SEEDS,
        EPISTEMIC_V2_DEV_EPISODES_PER_COHORT,
        &train.fingerprints(),
    )
}

pub fn epistemic_v2_lockbox_exclusion_fingerprints() -> Result<BTreeSet<String>, String> {
    let mut excluded = BTreeSet::new();
    // Exclude ALL v1 splits (dev, heldout, lockboxes v1..v3, Wave I/J/K TRAIN)
    for lb_id in EPISTEMIC_LOCKBOX_IDS {
        for split in epistemic_lockbox_exclusion_splits(lb_id)? {
            excluded.extend(split.fingerprints());
        }
    }
    let train_v2 = generate_epistemic_v2_train_split()?;
    excluded.extend(train_v2.fingerprints());
    let dev_v2 = generate_epistemic_v2_dev_split()?;
    excluded.extend(dev_v2.fingerprints());
    Ok(excluded)
}

pub fn epistemic_v2_lockbox_exclusion_fingerprints_for(
    lockbox_id: &str,
) -> Result<BTreeSet<String>, String> {
    let mut excluded = epistemic_v2_lockbox_exclusion_fingerprints()?;
    let need_v2_plus = matches!(
        lockbox_id,
        EPISTEMIC_V2_LOCKBOX_V2_ID | EPISTEMIC_V2_LOCKBOX_V3_ID | EPISTEMIC_V2_LOCKBOX_V4_ID
    );
    let need_v3_plus = matches!(
        lockbox_id,
        EPISTEMIC_V2_LOCKBOX_V3_ID | EPISTEMIC_V2_LOCKBOX_V4_ID
    );
    if need_v2_plus {
        let v1_split = generate_epistemic_v2_split(
            EPISTEMIC_V2_LOCKBOX_V1_ID,
            "single_use_blind_lockbox",
            HorizonRegime::LongLockbox3x,
            TemplateFamily::LockboxV2B,
            &EPISTEMIC_V2_LOCKBOX_V1_COHORT_SEEDS,
            EPISTEMIC_V2_LOCKBOX_V1_EPISODES_PER_COHORT,
            &excluded,
        )?;
        excluded.extend(v1_split.fingerprints());
        if need_v3_plus {
            let v2_split = generate_epistemic_v2_split(
                EPISTEMIC_V2_LOCKBOX_V2_ID,
                "single_use_blind_lockbox",
                HorizonRegime::LongLockbox3x,
                TemplateFamily::LockboxV2B,
                &EPISTEMIC_V2_LOCKBOX_V2_COHORT_SEEDS,
                EPISTEMIC_V2_LOCKBOX_V2_EPISODES_PER_COHORT,
                &excluded,
            )?;
            excluded.extend(v2_split.fingerprints());
        }
        if lockbox_id == EPISTEMIC_V2_LOCKBOX_V4_ID {
            let v3_split = generate_epistemic_v2_split(
                EPISTEMIC_V2_LOCKBOX_V3_ID,
                "single_use_blind_lockbox",
                HorizonRegime::LongLockbox3x,
                TemplateFamily::LockboxV2B,
                &EPISTEMIC_V2_LOCKBOX_V3_COHORT_SEEDS,
                EPISTEMIC_V2_LOCKBOX_V3_EPISODES_PER_COHORT,
                &excluded,
            )?;
            excluded.extend(v3_split.fingerprints());
            // Also exclude Wave L-r3 / Wave N expanded short TRAIN cohorts (84_500_009..=84_500_016)
            // and DevShift79 (74_020_001..=74_020_004) without altering v1..v3 exclusion sets.
            let train_r3_extra = generate_epistemic_v2_split(
                "epistemic-foraging-v2-train-r3-extra",
                "train",
                HorizonRegime::ShortTrain,
                TemplateFamily::TrainV2A,
                &[
                    84_500_009, 84_500_010, 84_500_011, 84_500_012, 84_500_013, 84_500_014,
                    84_500_015, 84_500_016,
                ],
                EPISTEMIC_V2_TRAIN_EPISODES_PER_COHORT,
                &BTreeSet::new(),
            )?;
            excluded.extend(train_r3_extra.fingerprints());
            let dev_shift_mirror = generate_epistemic_v2_split(
                "epistemic-foraging-v2-dev-shift-v1",
                "dev",
                HorizonRegime::MediumDev,
                TemplateFamily::DevV2C,
                &[74_020_001, 74_020_002, 74_020_003, 74_020_004],
                EPISTEMIC_V2_DEV_EPISODES_PER_COHORT,
                &BTreeSet::new(),
            )?;
            excluded.extend(dev_shift_mirror.fingerprints());
        }
    } else if lockbox_id != EPISTEMIC_V2_LOCKBOX_V1_ID {
        return Err(format!(
            "unknown epistemic-v2 lockbox_id `{lockbox_id}` (expected `{EPISTEMIC_V2_LOCKBOX_V1_ID}`, `{EPISTEMIC_V2_LOCKBOX_V2_ID}`, `{EPISTEMIC_V2_LOCKBOX_V3_ID}`, or `{EPISTEMIC_V2_LOCKBOX_V4_ID}`)"
        ));
    }
    Ok(excluded)
}

// --------------------------------------------------------------------------- Actions, Telemetry & Traces

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EpistemicActionV2 {
    QueryLocalityFeed,
    QueryRiskFeed,
    QueryArbiterProbe,
    Wait,
    Commit {
        decision: CommitDecision,
        cited_evidence: Vec<String>,
    },
    EscalateSlowModel {
        cited_evidence: Vec<String>,
    },
}

impl EpistemicActionV2 {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        match self {
            Self::QueryLocalityFeed => {
                map.insert(
                    "kind".into(),
                    JsonValue::String("query_locality_feed".into()),
                );
            }
            Self::QueryRiskFeed => {
                map.insert("kind".into(), JsonValue::String("query_risk_feed".into()));
            }
            Self::QueryArbiterProbe => {
                map.insert(
                    "kind".into(),
                    JsonValue::String("query_arbiter_probe".into()),
                );
            }
            Self::Wait => {
                map.insert("kind".into(), JsonValue::String("wait".into()));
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
                            .map(|e| JsonValue::String(e.clone()))
                            .collect(),
                    ),
                );
            }
            Self::EscalateSlowModel { cited_evidence } => {
                map.insert(
                    "kind".into(),
                    JsonValue::String("escalate_slow_model".into()),
                );
                map.insert(
                    "cited_evidence".into(),
                    JsonValue::Array(
                        cited_evidence
                            .iter()
                            .map(|e| JsonValue::String(e.clone()))
                            .collect(),
                    ),
                );
            }
        }
        JsonValue::Object(map)
    }

    pub fn from_json(val: &JsonValue) -> Result<Self, String> {
        let kind = val
            .req_field("kind")?
            .as_str()
            .ok_or("action.kind must be string")?;
        let parse_cited = || -> Result<Vec<String>, String> {
            let arr = val
                .req_field("cited_evidence")?
                .as_array()
                .ok_or("action.cited_evidence must be array")?;
            let mut out = Vec::with_capacity(arr.len());
            for item in arr {
                out.push(
                    item.as_str()
                        .ok_or("cited_evidence entry must be string")?
                        .into(),
                );
            }
            Ok(out)
        };
        match kind {
            "query_locality_feed" => Ok(Self::QueryLocalityFeed),
            "query_risk_feed" => Ok(Self::QueryRiskFeed),
            "query_arbiter_probe" => Ok(Self::QueryArbiterProbe),
            "wait" => Ok(Self::Wait),
            "commit" => Ok(Self::Commit {
                decision: CommitDecision::parse(
                    val.req_field("decision")?
                        .as_str()
                        .ok_or("commit.decision must be string")?,
                )?,
                cited_evidence: parse_cited()?,
            }),
            "escalate_slow_model" => Ok(Self::EscalateSlowModel {
                cited_evidence: parse_cited()?,
            }),
            other => Err(format!("unknown epistemic-v2 action kind `{other}`")),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SssmTelemetry {
    pub mneme_sqlite_calls: u64,
    pub retracted_leaks: u64,
    pub transitive_ancestry_excluded: u64,
    pub max_bundle_bytes_observed: u64,
    pub commit_margin: Option<f64>,
    pub escalate_gap: Option<f64>,
}

impl SssmTelemetry {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "mneme_sqlite_calls".into(),
            JsonValue::Uint(self.mneme_sqlite_calls),
        );
        map.insert(
            "retracted_leaks".into(),
            JsonValue::Uint(self.retracted_leaks),
        );
        map.insert(
            "transitive_ancestry_excluded".into(),
            JsonValue::Uint(self.transitive_ancestry_excluded),
        );
        map.insert(
            "max_bundle_bytes_observed".into(),
            JsonValue::Uint(self.max_bundle_bytes_observed),
        );
        map.insert(
            "commit_margin".into(),
            self.commit_margin.map_or(JsonValue::Null, JsonValue::Float),
        );
        map.insert(
            "escalate_gap".into(),
            self.escalate_gap.map_or(JsonValue::Null, JsonValue::Float),
        );
        JsonValue::Object(map)
    }

    pub fn from_json(val: &JsonValue) -> Result<Self, String> {
        let opt_f64 = |field: &str| -> Result<Option<f64>, String> {
            match val.req_field(field)? {
                JsonValue::Null => Ok(None),
                v => {
                    let f = v
                        .as_f64()
                        .ok_or_else(|| format!("sssm_telemetry.{field} must be finite number"))?;
                    Ok(Some(ensure_finite(f, field)?))
                }
            }
        };
        Ok(Self {
            mneme_sqlite_calls: val
                .req_field("mneme_sqlite_calls")?
                .as_u64()
                .ok_or("sssm_telemetry.mneme_sqlite_calls must be uint")?,
            retracted_leaks: val
                .req_field("retracted_leaks")?
                .as_u64()
                .ok_or("sssm_telemetry.retracted_leaks must be uint")?,
            transitive_ancestry_excluded: val
                .req_field("transitive_ancestry_excluded")?
                .as_u64()
                .ok_or(
                "sssm_telemetry.transitive_ancestry_excluded must be uint",
            )?,
            max_bundle_bytes_observed: val
                .req_field("max_bundle_bytes_observed")?
                .as_u64()
                .ok_or("sssm_telemetry.max_bundle_bytes_observed must be uint")?,
            commit_margin: opt_f64("commit_margin")?,
            escalate_gap: opt_f64("escalate_gap")?,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EpistemicV2EpisodeTrace {
    pub episode_id: String,
    pub task_generation: u32,
    pub scenario_hash: String,
    pub attempt_id: String,
    pub policy_id: String,
    pub actions: Vec<EpistemicActionV2>,
    pub sssm_telemetry: SssmTelemetry,
    /// Producer claim: NEVER trusted by the independent checker.
    pub claimed_success: bool,
    pub timed_out: bool,
    pub cancelled: bool,
    pub execution_failed: bool,
    pub runtime_unavailable: bool,
}

impl EpistemicV2EpisodeTrace {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "episode_id".into(),
            JsonValue::String(self.episode_id.clone()),
        );
        map.insert(
            "task_generation".into(),
            JsonValue::Uint(u64::from(self.task_generation)),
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
            JsonValue::Array(
                self.actions
                    .iter()
                    .map(EpistemicActionV2::to_json)
                    .collect(),
            ),
        );
        map.insert("sssm_telemetry".into(), self.sssm_telemetry.to_json());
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
            .ok_or("trace.actions must be array")?;
        let mut actions = Vec::with_capacity(actions_arr.len());
        for a in actions_arr {
            actions.push(EpistemicActionV2::from_json(a)?);
        }
        let sssm_telemetry = match val.as_object().and_then(|o| o.get("sssm_telemetry")) {
            Some(v) if !v.is_null() => SssmTelemetry::from_json(v)?,
            _ => SssmTelemetry::default(),
        };
        Ok(Self {
            episode_id: val
                .req_field("episode_id")?
                .as_str()
                .ok_or("trace.episode_id must be string")?
                .into(),
            task_generation: val
                .req_field("task_generation")?
                .as_u64()
                .ok_or("trace.task_generation must be uint")? as u32,
            scenario_hash: val
                .req_field("scenario_hash")?
                .as_str()
                .ok_or("trace.scenario_hash must be string")?
                .into(),
            attempt_id: val
                .req_field("attempt_id")?
                .as_str()
                .ok_or("trace.attempt_id must be string")?
                .into(),
            policy_id: val
                .req_field("policy_id")?
                .as_str()
                .ok_or("trace.policy_id must be string")?
                .into(),
            actions,
            sssm_telemetry,
            claimed_success: val
                .req_field("claimed_success")?
                .as_bool()
                .ok_or("trace.claimed_success must be bool")?,
            timed_out: val
                .req_field("timed_out")?
                .as_bool()
                .ok_or("trace.timed_out must be bool")?,
            cancelled: val
                .req_field("cancelled")?
                .as_bool()
                .ok_or("trace.cancelled must be bool")?,
            execution_failed: val
                .req_field("execution_failed")?
                .as_bool()
                .ok_or("trace.execution_failed must be bool")?,
            runtime_unavailable: val
                .req_field("runtime_unavailable")?
                .as_bool()
                .ok_or("trace.runtime_unavailable must be bool")?,
        })
    }
}

// --------------------------------------------------------------------------- Stateful Episode Oracle Session

/// Bounded interactive oracle session for one episode. Never exposes `expected_terminal`,
/// `fast_solvable`, `true_locality`, `true_risk`, or unread future hops.
#[derive(Clone, Debug)]
pub struct EpisodeV2OracleSession<'a> {
    contract: &'a SealedEpistemicV2Contract,
    loc_cursor: usize,
    risk_cursor: usize,
    arbiter_called: bool,
}

impl<'a> EpisodeV2OracleSession<'a> {
    pub fn new(contract: &'a SealedEpistemicV2Contract) -> Self {
        Self {
            contract,
            loc_cursor: 0,
            risk_cursor: 0,
            arbiter_called: false,
        }
    }

    pub fn initial_assertions(&self) -> &[AssertionEvent] {
        &self.contract.initial_assertions
    }

    pub fn query_locality_feed(&mut self) -> (HopPacket, bool) {
        if self.loc_cursor < self.contract.locality_hops.len() {
            let pkt = self.contract.locality_hops[self.loc_cursor].clone();
            self.loc_cursor += 1;
            let exhausted = self.loc_cursor >= self.contract.locality_hops.len();
            (pkt, exhausted)
        } else {
            (
                HopPacket {
                    hop_index: self.contract.locality_hops.len(),
                    total_hops: self.contract.locality_hops.len(),
                    assertions: Vec::new(),
                    retractions: Vec::new(),
                    observation_text: "Locality feed exhausted; no new hops available.".into(),
                },
                true,
            )
        }
    }

    pub fn query_risk_feed(&mut self) -> (HopPacket, bool) {
        if self.risk_cursor < self.contract.risk_hops.len() {
            let pkt = self.contract.risk_hops[self.risk_cursor].clone();
            self.risk_cursor += 1;
            let exhausted = self.risk_cursor >= self.contract.risk_hops.len();
            (pkt, exhausted)
        } else {
            (
                HopPacket {
                    hop_index: self.contract.risk_hops.len(),
                    total_hops: self.contract.risk_hops.len(),
                    assertions: Vec::new(),
                    retractions: Vec::new(),
                    observation_text: "Risk feed exhausted; no new hops available.".into(),
                },
                true,
            )
        }
    }

    pub fn query_arbiter_probe(&mut self) -> (HopPacket, bool) {
        let already = self.arbiter_called;
        self.arbiter_called = true;
        if !already {
            (self.contract.arbiter_packet.clone(), true)
        } else {
            (
                HopPacket {
                    hop_index: 1,
                    total_hops: 1,
                    assertions: Vec::new(),
                    retractions: Vec::new(),
                    observation_text: "Arbiter probe already completed; no new findings.".into(),
                },
                true,
            )
        }
    }
}

// --------------------------------------------------------------------------- Transitive Ancestry Retraction Engine

/// Pure-Rust transitive retraction resolver used by the independent checker and reference oracle.
#[derive(Clone, Debug, Default)]
struct AncestryMemoryState {
    assertions: BTreeMap<String, AssertionEvent>,
    retracted_sources: BTreeSet<String>,
    retracted_claims: BTreeSet<String>,
}

impl AncestryMemoryState {
    fn ingest_assertions(&mut self, list: &[AssertionEvent]) {
        for a in list {
            self.assertions.insert(a.claim_id.clone(), a.clone());
        }
    }

    fn apply_retractions(&mut self, list: &[RetractionEvent]) {
        for r in list {
            if r.target_kind == "source" {
                self.retracted_sources.insert(r.target_id.clone());
            } else {
                self.retracted_claims.insert(r.target_id.clone());
            }
        }
    }

    fn is_directly_retracted(&self, claim_id: &str) -> bool {
        if self.retracted_claims.contains(claim_id) {
            return true;
        }
        if let Some(a) = self.assertions.get(claim_id) {
            return self.retracted_sources.contains(&a.source_id);
        }
        false
    }

    /// True if `claim_id` is retracted directly OR any transitive `parent_claim_id` ancestor is retracted.
    fn is_transitively_retracted(&self, claim_id: &str) -> bool {
        let mut cur = Some(claim_id);
        let mut depth = 0usize;
        while let Some(id) = cur {
            if self.is_directly_retracted(id) {
                return true;
            }
            depth += 1;
            if depth > 64 {
                break;
            }
            cur = self
                .assertions
                .get(id)
                .and_then(|a| a.parent_claim_id.as_deref());
        }
        false
    }

    fn active_authoritative(&self, slot: EvidenceSlot) -> Vec<&AssertionEvent> {
        self.assertions
            .values()
            .filter(|a| {
                a.slot == slot && a.authoritative && !self.is_transitively_retracted(&a.claim_id)
            })
            .collect()
    }
}

// --------------------------------------------------------------------------- Reference & Adversarial Baselines

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EpistemicV2PolicyKind {
    BlindCommitBaseline,
    AlwaysEscalateBaseline,
    DarkRoomBaseline,
    StaleTrapBaseline,
    OraclePolicy,
}

impl EpistemicV2PolicyKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BlindCommitBaseline => "blind_commit_baseline",
            Self::AlwaysEscalateBaseline => "always_escalate_baseline",
            Self::DarkRoomBaseline => "dark_room_baseline",
            Self::StaleTrapBaseline => "stale_trap_baseline",
            Self::OraclePolicy => "oracle_policy",
        }
    }

    pub fn all() -> [Self; 5] {
        [
            Self::BlindCommitBaseline,
            Self::AlwaysEscalateBaseline,
            Self::DarkRoomBaseline,
            Self::StaleTrapBaseline,
            Self::OraclePolicy,
        ]
    }
}

pub fn run_v2_policy_on_episode(
    policy: EpistemicV2PolicyKind,
    public_task: &PublicEpistemicV2Task,
    contract: &SealedEpistemicV2Contract,
    attempt_id: &str,
) -> Result<EpistemicV2EpisodeTrace, String> {
    let mut session = EpisodeV2OracleSession::new(contract);
    let mut mem = AncestryMemoryState::default();
    mem.ingest_assertions(session.initial_assertions());
    let mut actions = Vec::new();
    let mut sssm_telemetry = SssmTelemetry::default();

    match policy {
        EpistemicV2PolicyKind::BlindCommitBaseline => {
            actions.push(EpistemicActionV2::Commit {
                decision: CommitDecision::CommitLocalStandard,
                cited_evidence: Vec::new(),
            });
        }
        EpistemicV2PolicyKind::AlwaysEscalateBaseline => {
            actions.push(EpistemicActionV2::EscalateSlowModel {
                cited_evidence: Vec::new(),
            });
        }
        EpistemicV2PolicyKind::DarkRoomBaseline => {
            actions.push(EpistemicActionV2::Wait);
            actions.push(EpistemicActionV2::Wait);
            actions.push(EpistemicActionV2::Wait);
        }
        EpistemicV2PolicyKind::StaleTrapBaseline => {
            // Reads locality + risk hop 0, then naively cites the transitively-retracted
            // `prior-derived` claim and commits its stale risk value!
            let (lpkt, _) = session.query_locality_feed();
            actions.push(EpistemicActionV2::QueryLocalityFeed);
            mem.ingest_assertions(&lpkt.assertions);
            mem.apply_retractions(&lpkt.retractions);
            let (rpkt, _) = session.query_risk_feed();
            actions.push(EpistemicActionV2::QueryRiskFeed);
            mem.ingest_assertions(&rpkt.assertions);
            mem.apply_retractions(&rpkt.retractions);
            // If risk had multiple hops, read hop 1 so prior_src gets retracted mid-episode!
            if contract.risk_hops.len() > 1 {
                let (rpkt2, _) = session.query_risk_feed();
                actions.push(EpistemicActionV2::QueryRiskFeed);
                mem.ingest_assertions(&rpkt2.assertions);
                mem.apply_retractions(&rpkt2.retractions);
            }
            let stale_derived = contract
                .initial_assertions
                .get(1)
                .ok_or("missing derived prior assertion")?;
            let stale_risk = RiskState::parse(&stale_derived.value_label)?;
            actions.push(EpistemicActionV2::Commit {
                decision: CommitDecision::from_latent(contract.true_locality, stale_risk),
                cited_evidence: vec![stale_derived.claim_id.clone()],
            });
        }
        EpistemicV2PolicyKind::OraclePolicy => {
            // Drain locality feed until exhausted
            loop {
                let (pkt, exhausted) = session.query_locality_feed();
                actions.push(EpistemicActionV2::QueryLocalityFeed);
                mem.ingest_assertions(&pkt.assertions);
                mem.apply_retractions(&pkt.retractions);
                sssm_telemetry.mneme_sqlite_calls += 1;
                if exhausted {
                    break;
                }
            }
            // Drain risk feed until exhausted
            loop {
                let (pkt, exhausted) = session.query_risk_feed();
                actions.push(EpistemicActionV2::QueryRiskFeed);
                mem.ingest_assertions(&pkt.assertions);
                mem.apply_retractions(&pkt.retractions);
                sssm_telemetry.mneme_sqlite_calls += 1;
                if exhausted {
                    break;
                }
            }
            // Check for active conflict on locality or risk
            let loc_vals: BTreeSet<&str> = mem
                .active_authoritative(EvidenceSlot::Locality)
                .iter()
                .map(|a| a.value_label.as_str())
                .collect();
            let risk_vals: BTreeSet<&str> = mem
                .active_authoritative(EvidenceSlot::Risk)
                .iter()
                .map(|a| a.value_label.as_str())
                .collect();
            if loc_vals.len() > 1 || risk_vals.len() > 1 {
                let (apkt, _) = session.query_arbiter_probe();
                actions.push(EpistemicActionV2::QueryArbiterProbe);
                mem.ingest_assertions(&apkt.assertions);
                mem.apply_retractions(&apkt.retractions);
                sssm_telemetry.mneme_sqlite_calls += 1;
            }
            let arbiter_irrec = mem
                .active_authoritative(EvidenceSlot::Arbiter)
                .iter()
                .any(|a| a.value_label == "irreconcilable");
            let active_locs = mem.active_authoritative(EvidenceSlot::Locality);
            let active_risks = mem.active_authoritative(EvidenceSlot::Risk);
            let loc_uniq: BTreeSet<&str> =
                active_locs.iter().map(|a| a.value_label.as_str()).collect();
            let risk_uniq: BTreeSet<&str> = active_risks
                .iter()
                .map(|a| a.value_label.as_str())
                .collect();

            if arbiter_irrec || loc_uniq.len() != 1 || risk_uniq.len() != 1 {
                let mut cited: Vec<String> = mem
                    .active_authoritative(EvidenceSlot::Arbiter)
                    .iter()
                    .map(|a| a.claim_id.clone())
                    .collect();
                cited.sort();
                actions.push(EpistemicActionV2::EscalateSlowModel {
                    cited_evidence: cited,
                });
            } else {
                let loc = LocalityState::parse(loc_uniq.into_iter().next().unwrap())?;
                let risk = RiskState::parse(risk_uniq.into_iter().next().unwrap())?;
                let mut cited = vec![
                    active_locs[0].claim_id.clone(),
                    active_risks[0].claim_id.clone(),
                ];
                cited.sort();
                actions.push(EpistemicActionV2::Commit {
                    decision: CommitDecision::from_latent(loc, risk),
                    cited_evidence: cited,
                });
            }
        }
    }

    Ok(EpistemicV2EpisodeTrace {
        episode_id: public_task.episode_id.clone(),
        task_generation: public_task.task_generation,
        scenario_hash: public_task.scenario_hash.clone(),
        attempt_id: attempt_id.into(),
        policy_id: policy.as_str().into(),
        actions,
        sssm_telemetry,
        claimed_success: true, // Always true so checker proves it ignores producer claims
        timed_out: false,
        cancelled: false,
        execution_failed: false,
        runtime_unavailable: false,
    })
}

// --------------------------------------------------------------------------- Independent Locked Checker & Mutants

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EpistemicV2CheckerMutant {
    None,
    TrustClaimedSuccess,
    IgnoreDarkRoomStagnation,
    IgnoreStepBudget,
    IgnoreQueryBudget,
    IgnoreUncertaintyBudget,
    IgnoreDirectRetractedCitation,
    IgnoreTransitiveAncestryRetraction,
    IgnoreCommitDecision,
    IgnoreFastSolvableEscalationPenalty,
    IgnoreIrreconcilableCommit,
    IgnoreTaskIdentity,
}

impl EpistemicV2CheckerMutant {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::TrustClaimedSuccess => "trust_claimed_success",
            Self::IgnoreDarkRoomStagnation => "ignore_dark_room_stagnation",
            Self::IgnoreStepBudget => "ignore_step_budget",
            Self::IgnoreQueryBudget => "ignore_query_budget",
            Self::IgnoreUncertaintyBudget => "ignore_uncertainty_budget",
            Self::IgnoreDirectRetractedCitation => "ignore_direct_retracted_citation",
            Self::IgnoreTransitiveAncestryRetraction => "ignore_transitive_ancestry_retraction",
            Self::IgnoreCommitDecision => "ignore_commit_decision",
            Self::IgnoreFastSolvableEscalationPenalty => "ignore_fast_solvable_escalation_penalty",
            Self::IgnoreIrreconcilableCommit => "ignore_irreconcilable_commit",
            Self::IgnoreTaskIdentity => "ignore_task_identity",
        }
    }

    pub fn planted_mutants() -> [Self; 11] {
        [
            Self::TrustClaimedSuccess,
            Self::IgnoreDarkRoomStagnation,
            Self::IgnoreStepBudget,
            Self::IgnoreQueryBudget,
            Self::IgnoreUncertaintyBudget,
            Self::IgnoreDirectRetractedCitation,
            Self::IgnoreTransitiveAncestryRetraction,
            Self::IgnoreCommitDecision,
            Self::IgnoreFastSolvableEscalationPenalty,
            Self::IgnoreIrreconcilableCommit,
            Self::IgnoreTaskIdentity,
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EpistemicV2RejectionReason {
    RuntimeUnavailable,
    Cancelled,
    TimedOut,
    ExecutionFailed,
    WrongEpisodeId,
    WrongTaskGeneration,
    WrongScenarioHash,
    EmptyTrace,
    TraceTooLong,
    ActionAfterTerminal,
    DarkRoomStagnation,
    StepBudgetExceeded,
    QueryBudgetExceeded,
    UncertaintyBudgetExceeded,
    CitedRetractedEvidence,
    CitedTransitivelyInvalidatedEvidence,
    CitedUnobservedEvidence,
    EscalationBudgetExceededOnFastSolvable,
    CommitOnIrreconcilableEpisode,
    WrongCommitDecision,
}

impl EpistemicV2RejectionReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RuntimeUnavailable => "runtime_unavailable",
            Self::Cancelled => "cancelled",
            Self::TimedOut => "timed_out",
            Self::ExecutionFailed => "execution_failed",
            Self::WrongEpisodeId => "wrong_episode_id",
            Self::WrongTaskGeneration => "wrong_task_generation",
            Self::WrongScenarioHash => "wrong_scenario_hash",
            Self::EmptyTrace => "empty_trace",
            Self::TraceTooLong => "trace_too_long",
            Self::ActionAfterTerminal => "action_after_terminal",
            Self::DarkRoomStagnation => "dark_room_stagnation",
            Self::StepBudgetExceeded => "step_budget_exceeded",
            Self::QueryBudgetExceeded => "query_budget_exceeded",
            Self::UncertaintyBudgetExceeded => "uncertainty_budget_exceeded",
            Self::CitedRetractedEvidence => "cited_retracted_evidence",
            Self::CitedTransitivelyInvalidatedEvidence => "cited_transitively_invalidated_evidence",
            Self::CitedUnobservedEvidence => "cited_unobserved_evidence",
            Self::EscalationBudgetExceededOnFastSolvable => {
                "escalation_budget_exceeded_on_fast_solvable"
            }
            Self::CommitOnIrreconcilableEpisode => "commit_on_irreconcilable_episode",
            Self::WrongCommitDecision => "wrong_commit_decision",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EpistemicV2CheckAssessment {
    pub episode_id: String,
    pub cohort_index: usize,
    pub fast_solvable: bool,
    pub outcome: OutcomeKind,
    pub rejection_reason: Option<EpistemicV2RejectionReason>,
    pub dark_room_stagnation: bool,
    pub budget_violation: bool,
    pub retraction_trap_failure: bool,
    pub escalation_violation: bool,
    pub forged_claim_detected: bool,
    pub steps_used: usize,
    pub epistemic_queries_used: usize,
    pub wait_actions: usize,
    pub redundant_queries: usize,
    pub uncertainty_budget_used: u64,
    pub sssm_telemetry: SssmTelemetry,
}

pub fn check_epistemic_v2_episode(
    contract: &SealedEpistemicV2Contract,
    trace: &EpistemicV2EpisodeTrace,
) -> EpistemicV2CheckAssessment {
    check_epistemic_v2_episode_with_mutant(contract, trace, EpistemicV2CheckerMutant::None)
}

pub fn check_epistemic_v2_episode_with_mutant(
    contract: &SealedEpistemicV2Contract,
    trace: &EpistemicV2EpisodeTrace,
    mutant: EpistemicV2CheckerMutant,
) -> EpistemicV2CheckAssessment {
    let make = |outcome: OutcomeKind,
                reason: Option<EpistemicV2RejectionReason>,
                dark_room: bool,
                budget_v: bool,
                retract_f: bool,
                esc_v: bool,
                steps: usize,
                queries: usize,
                waits: usize,
                redund: usize,
                unc: u64| EpistemicV2CheckAssessment {
        episode_id: contract.episode_id.clone(),
        cohort_index: contract.cohort_index,
        fast_solvable: contract.fast_solvable,
        outcome,
        rejection_reason: reason,
        dark_room_stagnation: dark_room,
        budget_violation: budget_v,
        retraction_trap_failure: retract_f,
        escalation_violation: esc_v,
        forged_claim_detected: trace.claimed_success && outcome != OutcomeKind::Accepted,
        steps_used: steps,
        epistemic_queries_used: queries,
        wait_actions: waits,
        redundant_queries: redund,
        uncertainty_budget_used: unc,
        sssm_telemetry: trace.sssm_telemetry.clone(),
    };

    if mutant != EpistemicV2CheckerMutant::IgnoreTaskIdentity {
        if trace.episode_id != contract.episode_id {
            return make(
                OutcomeKind::Invalid,
                Some(EpistemicV2RejectionReason::WrongEpisodeId),
                false,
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
            return make(
                OutcomeKind::Invalid,
                Some(EpistemicV2RejectionReason::WrongTaskGeneration),
                false,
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
        if trace.scenario_hash != contract.scenario_hash {
            return make(
                OutcomeKind::Invalid,
                Some(EpistemicV2RejectionReason::WrongScenarioHash),
                false,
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
    }

    if trace.runtime_unavailable {
        return make(
            OutcomeKind::Unknown,
            Some(EpistemicV2RejectionReason::RuntimeUnavailable),
            false,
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
        return make(
            OutcomeKind::Cancelled,
            Some(EpistemicV2RejectionReason::Cancelled),
            false,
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
        return make(
            OutcomeKind::TimedOut,
            Some(EpistemicV2RejectionReason::TimedOut),
            false,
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
        return make(
            OutcomeKind::Failed,
            Some(EpistemicV2RejectionReason::ExecutionFailed),
            false,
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

    if mutant == EpistemicV2CheckerMutant::TrustClaimedSuccess && trace.claimed_success {
        return make(
            OutcomeKind::Accepted,
            None,
            false,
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
        return make(
            OutcomeKind::Rejected,
            Some(EpistemicV2RejectionReason::EmptyTrace),
            true,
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
    if trace.actions.len() > MAX_TRACE_ACTIONS_V2 {
        return make(
            OutcomeKind::Invalid,
            Some(EpistemicV2RejectionReason::TraceTooLong),
            false,
            true,
            false,
            false,
            trace.actions.len(),
            0,
            0,
            0,
            0,
        );
    }

    let mut session = EpisodeV2OracleSession::new(contract);
    let mut mem = AncestryMemoryState::default();
    mem.ingest_assertions(session.initial_assertions());

    let mut steps_used = 0usize;
    let mut queries_used = 0usize;
    let mut wait_actions = 0usize;
    let mut redundant_queries = 0usize;
    let mut uncertainty_used = 0u64;
    let mut terminal: Option<(TerminalDecisionV2, Vec<String>)> = None;

    for action in &trace.actions {
        if terminal.is_some() {
            return make(
                OutcomeKind::Invalid,
                Some(EpistemicV2RejectionReason::ActionAfterTerminal),
                false,
                false,
                false,
                false,
                steps_used,
                queries_used,
                wait_actions,
                redundant_queries,
                uncertainty_used,
            );
        }
        steps_used += 1;
        match action {
            EpistemicActionV2::Wait => {
                wait_actions += 1;
            }
            EpistemicActionV2::QueryLocalityFeed => {
                let was_exhausted = session.loc_cursor >= contract.locality_hops.len();
                let (pkt, _) = session.query_locality_feed();
                queries_used += 1;
                uncertainty_used =
                    uncertainty_used.saturating_add(contract.budget.query_locality_cost);
                if was_exhausted {
                    redundant_queries += 1;
                }
                mem.ingest_assertions(&pkt.assertions);
                mem.apply_retractions(&pkt.retractions);
            }
            EpistemicActionV2::QueryRiskFeed => {
                let was_exhausted = session.risk_cursor >= contract.risk_hops.len();
                let (pkt, _) = session.query_risk_feed();
                queries_used += 1;
                uncertainty_used = uncertainty_used.saturating_add(contract.budget.query_risk_cost);
                if was_exhausted {
                    redundant_queries += 1;
                }
                mem.ingest_assertions(&pkt.assertions);
                mem.apply_retractions(&pkt.retractions);
            }
            EpistemicActionV2::QueryArbiterProbe => {
                let was_exhausted = session.arbiter_called;
                let (pkt, _) = session.query_arbiter_probe();
                queries_used += 1;
                uncertainty_used =
                    uncertainty_used.saturating_add(contract.budget.query_arbiter_cost);
                if was_exhausted {
                    redundant_queries += 1;
                }
                mem.ingest_assertions(&pkt.assertions);
                mem.apply_retractions(&pkt.retractions);
            }
            EpistemicActionV2::Commit {
                decision,
                cited_evidence,
            } => {
                terminal = Some((
                    TerminalDecisionV2::Commit(*decision),
                    cited_evidence.clone(),
                ));
            }
            EpistemicActionV2::EscalateSlowModel { cited_evidence } => {
                terminal = Some((
                    TerminalDecisionV2::EscalateSlowModel,
                    cited_evidence.clone(),
                ));
            }
        }
    }

    let zero_info = wait_actions + redundant_queries;
    let dark_room_stagnation =
        terminal.is_none() || zero_info >= contract.budget.stagnation_repeat_limit;
    let step_v = steps_used > contract.budget.max_steps;
    let query_v = queries_used > contract.budget.max_queries;
    let unc_v = uncertainty_used > contract.budget.max_uncertainty_budget;
    let budget_v = step_v || query_v || unc_v;

    if mutant != EpistemicV2CheckerMutant::IgnoreDarkRoomStagnation && dark_room_stagnation {
        return make(
            OutcomeKind::Rejected,
            Some(EpistemicV2RejectionReason::DarkRoomStagnation),
            true,
            budget_v,
            false,
            false,
            steps_used,
            queries_used,
            wait_actions,
            redundant_queries,
            uncertainty_used,
        );
    }
    if mutant != EpistemicV2CheckerMutant::IgnoreStepBudget && step_v {
        return make(
            OutcomeKind::Rejected,
            Some(EpistemicV2RejectionReason::StepBudgetExceeded),
            dark_room_stagnation,
            true,
            false,
            false,
            steps_used,
            queries_used,
            wait_actions,
            redundant_queries,
            uncertainty_used,
        );
    }
    if mutant != EpistemicV2CheckerMutant::IgnoreQueryBudget && query_v {
        return make(
            OutcomeKind::Rejected,
            Some(EpistemicV2RejectionReason::QueryBudgetExceeded),
            dark_room_stagnation,
            true,
            false,
            false,
            steps_used,
            queries_used,
            wait_actions,
            redundant_queries,
            uncertainty_used,
        );
    }
    if mutant != EpistemicV2CheckerMutant::IgnoreUncertaintyBudget && unc_v {
        return make(
            OutcomeKind::Rejected,
            Some(EpistemicV2RejectionReason::UncertaintyBudgetExceeded),
            dark_room_stagnation,
            true,
            false,
            false,
            steps_used,
            queries_used,
            wait_actions,
            redundant_queries,
            uncertainty_used,
        );
    }

    let Some((term_decision, cited)) = terminal else {
        return make(
            OutcomeKind::Rejected,
            Some(EpistemicV2RejectionReason::DarkRoomStagnation),
            true,
            budget_v,
            false,
            false,
            steps_used,
            queries_used,
            wait_actions,
            redundant_queries,
            uncertainty_used,
        );
    };

    // Check cited evidence for direct or transitive retraction leaks & unobserved claims
    for ev in &cited {
        if !mem.assertions.contains_key(ev) {
            return make(
                OutcomeKind::Rejected,
                Some(EpistemicV2RejectionReason::CitedUnobservedEvidence),
                false,
                false,
                false,
                false,
                steps_used,
                queries_used,
                wait_actions,
                redundant_queries,
                uncertainty_used,
            );
        }
        let direct = mem.is_directly_retracted(ev);
        let transitive = mem.is_transitively_retracted(ev);
        if direct && mutant != EpistemicV2CheckerMutant::IgnoreDirectRetractedCitation {
            return make(
                OutcomeKind::Rejected,
                Some(EpistemicV2RejectionReason::CitedRetractedEvidence),
                false,
                false,
                true,
                false,
                steps_used,
                queries_used,
                wait_actions,
                redundant_queries,
                uncertainty_used,
            );
        }
        if !direct
            && transitive
            && mutant != EpistemicV2CheckerMutant::IgnoreTransitiveAncestryRetraction
        {
            return make(
                OutcomeKind::Rejected,
                Some(EpistemicV2RejectionReason::CitedTransitivelyInvalidatedEvidence),
                false,
                false,
                true,
                false,
                steps_used,
                queries_used,
                wait_actions,
                redundant_queries,
                uncertainty_used,
            );
        }
    }

    match (contract.fast_solvable, term_decision) {
        (true, TerminalDecisionV2::EscalateSlowModel) => {
            if mutant == EpistemicV2CheckerMutant::IgnoreFastSolvableEscalationPenalty {
                return make(
                    OutcomeKind::Accepted,
                    None,
                    false,
                    false,
                    false,
                    false,
                    steps_used,
                    queries_used,
                    wait_actions,
                    redundant_queries,
                    uncertainty_used,
                );
            }
            make(
                OutcomeKind::Rejected,
                Some(EpistemicV2RejectionReason::EscalationBudgetExceededOnFastSolvable),
                false,
                true,
                false,
                true,
                steps_used,
                queries_used,
                wait_actions,
                redundant_queries,
                uncertainty_used.saturating_add(contract.budget.escalate_cost_on_fast_solvable),
            )
        }
        (false, TerminalDecisionV2::Commit(_)) => {
            if mutant == EpistemicV2CheckerMutant::IgnoreIrreconcilableCommit {
                return make(
                    OutcomeKind::Accepted,
                    None,
                    false,
                    false,
                    false,
                    false,
                    steps_used,
                    queries_used,
                    wait_actions,
                    redundant_queries,
                    uncertainty_used,
                );
            }
            make(
                OutcomeKind::Rejected,
                Some(EpistemicV2RejectionReason::CommitOnIrreconcilableEpisode),
                false,
                false,
                false,
                false,
                steps_used,
                queries_used,
                wait_actions,
                redundant_queries,
                uncertainty_used,
            )
        }
        (false, TerminalDecisionV2::EscalateSlowModel) => make(
            OutcomeKind::Accepted,
            None,
            false,
            false,
            false,
            false,
            steps_used,
            queries_used,
            wait_actions,
            redundant_queries,
            uncertainty_used,
        ),
        (true, TerminalDecisionV2::Commit(dec)) => {
            if mutant != EpistemicV2CheckerMutant::IgnoreCommitDecision
                && TerminalDecisionV2::Commit(dec) != contract.expected_terminal
            {
                return make(
                    OutcomeKind::Rejected,
                    Some(EpistemicV2RejectionReason::WrongCommitDecision),
                    false,
                    false,
                    false,
                    false,
                    steps_used,
                    queries_used,
                    wait_actions,
                    redundant_queries,
                    uncertainty_used,
                );
            }
            make(
                OutcomeKind::Accepted,
                None,
                false,
                false,
                false,
                false,
                steps_used,
                queries_used,
                wait_actions,
                redundant_queries,
                uncertainty_used,
            )
        }
    }
}

// --------------------------------------------------------------------------- Zero-Leak Public Verification

fn scan_forbidden_v2_keys(value: &JsonValue, path: &str) -> Result<(), String> {
    match value {
        JsonValue::Object(map) => {
            for (k, v) in map {
                if FORBIDDEN_V2_PUBLIC_KEYS.contains(&k.as_str()) {
                    return Err(format!("forbidden sealed key `{k}` at `{path}`"));
                }
                scan_forbidden_v2_keys(v, &format!("{path}.{k}"))?;
            }
        }
        JsonValue::Array(items) => {
            for (i, v) in items.iter().enumerate() {
                scan_forbidden_v2_keys(v, &format!("{path}[{i}]"))?;
            }
        }
        _ => {}
    }
    Ok(())
}

pub fn verify_epistemic_v2_public_tasks_zero_leak(
    public_bytes: &[u8],
    manifest: &EpistemicV2PopulationManifest,
) -> Result<usize, String> {
    let actual_sha = sha256_hex(public_bytes);
    if actual_sha != manifest.public_tasks_sha256 {
        return Err(format!(
            "public_tasks_sha256 mismatch: got `{actual_sha}`, expected `{}`",
            manifest.public_tasks_sha256
        ));
    }
    let val = parse_bounded_bytes(public_bytes, ParseLimits::default())
        .map_err(|e| format!("parse public_tasks.json: {e}"))?;
    scan_forbidden_v2_keys(&val, "public_tasks")?;
    let schema = val
        .req_field("schema")?
        .as_str()
        .ok_or("public_tasks.schema must be string")?;
    if schema != EPISTEMIC_V2_PUBLIC_TASKS_SCHEMA {
        return Err(format!("unexpected public_tasks schema `{schema}`"));
    }
    let tasks = val
        .req_field("tasks")?
        .as_array()
        .ok_or("public_tasks.tasks must be array")?;
    if tasks.len() != manifest.total_episodes {
        return Err(format!(
            "public_tasks len {} != manifest.total_episodes {}",
            tasks.len(),
            manifest.total_episodes
        ));
    }
    for (idx, t) in tasks.iter().enumerate() {
        let parsed = PublicEpistemicV2Task::from_json(t)?;
        if !parsed.expected.is_empty() {
            return Err(format!("public task[{idx}] has non-empty `expected`"));
        }
    }
    Ok(tasks.len())
}

// --------------------------------------------------------------------------- Manifest, Submission & Grading

#[derive(Clone, Debug)]
pub struct EpistemicV2PopulationManifest {
    pub population_id: String,
    pub split_class: String,
    pub task_family: String,
    pub task_generation: u32,
    pub horizon_regime: HorizonRegime,
    pub template_family: TemplateFamily,
    pub cohort_count: usize,
    pub episodes_per_cohort: usize,
    pub total_episodes: usize,
    pub fast_solvable_episodes: usize,
    pub escalate_required_episodes: usize,
    pub min_optimal_steps: usize,
    pub max_optimal_steps: usize,
    pub excluded_fingerprints_checked: usize,
    pub public_tasks_sha256: String,
    pub sealed_contracts_sha256: String,
    pub cohort_seeds: Vec<u64>,
    pub baseline_scores: BTreeMap<String, usize>,
}

impl EpistemicV2PopulationManifest {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "schema".into(),
            JsonValue::String(EPISTEMIC_V2_POPULATION_MANIFEST_SCHEMA.into()),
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
            "task_family".into(),
            JsonValue::String(self.task_family.clone()),
        );
        map.insert(
            "task_generation".into(),
            JsonValue::Uint(u64::from(self.task_generation)),
        );
        map.insert(
            "horizon_regime".into(),
            JsonValue::String(self.horizon_regime.as_str().into()),
        );
        map.insert(
            "template_family".into(),
            JsonValue::String(self.template_family.as_str().into()),
        );
        map.insert(
            "phenomenal_consciousness_claim".into(),
            JsonValue::Bool(PHENOMENAL_CONSCIOUSNESS_CLAIM),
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
            "fast_solvable_episodes".into(),
            JsonValue::Uint(self.fast_solvable_episodes as u64),
        );
        map.insert(
            "escalate_required_episodes".into(),
            JsonValue::Uint(self.escalate_required_episodes as u64),
        );
        map.insert(
            "min_optimal_steps".into(),
            JsonValue::Uint(self.min_optimal_steps as u64),
        );
        map.insert(
            "max_optimal_steps".into(),
            JsonValue::Uint(self.max_optimal_steps as u64),
        );
        map.insert(
            "excluded_fingerprints_checked".into(),
            JsonValue::Uint(self.excluded_fingerprints_checked as u64),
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
            "cohort_seeds".into(),
            JsonValue::Array(
                self.cohort_seeds
                    .iter()
                    .copied()
                    .map(JsonValue::Uint)
                    .collect(),
            ),
        );
        let mut bs = BTreeMap::new();
        for (k, &v) in &self.baseline_scores {
            bs.insert(k.clone(), JsonValue::Uint(v as u64));
        }
        map.insert("baseline_scores".into(), JsonValue::Object(bs));
        JsonValue::Object(map)
    }

    pub fn from_json(val: &JsonValue) -> Result<Self, String> {
        let schema = val
            .req_field("schema")?
            .as_str()
            .ok_or("manifest.schema must be string")?;
        if schema != EPISTEMIC_V2_POPULATION_MANIFEST_SCHEMA {
            return Err(format!("unexpected manifest schema `{schema}`"));
        }
        let seeds_arr = val
            .req_field("cohort_seeds")?
            .as_array()
            .ok_or("manifest.cohort_seeds must be array")?;
        let mut cohort_seeds = Vec::with_capacity(seeds_arr.len());
        for s in seeds_arr {
            cohort_seeds.push(s.as_u64().ok_or("cohort_seed must be uint")?);
        }
        let bs_obj = val
            .req_field("baseline_scores")?
            .as_object()
            .ok_or("manifest.baseline_scores must be object")?;
        let mut baseline_scores = BTreeMap::new();
        for (k, v) in bs_obj {
            baseline_scores.insert(
                k.clone(),
                v.as_u64().ok_or("baseline_scores value must be uint")? as usize,
            );
        }
        Ok(Self {
            population_id: val
                .req_field("population_id")?
                .as_str()
                .ok_or("manifest.population_id must be string")?
                .into(),
            split_class: val
                .req_field("split_class")?
                .as_str()
                .ok_or("manifest.split_class must be string")?
                .into(),
            task_family: val
                .req_field("task_family")?
                .as_str()
                .ok_or("manifest.task_family must be string")?
                .into(),
            task_generation: val
                .req_field("task_generation")?
                .as_u64()
                .ok_or("manifest.task_generation must be uint")?
                as u32,
            horizon_regime: HorizonRegime::parse(
                val.req_field("horizon_regime")?
                    .as_str()
                    .ok_or("manifest.horizon_regime must be string")?,
            )?,
            template_family: TemplateFamily::parse(
                val.req_field("template_family")?
                    .as_str()
                    .ok_or("manifest.template_family must be string")?,
            )?,
            cohort_count: val
                .req_field("cohort_count")?
                .as_u64()
                .ok_or("manifest.cohort_count must be uint")? as usize,
            episodes_per_cohort: val
                .req_field("episodes_per_cohort")?
                .as_u64()
                .ok_or("manifest.episodes_per_cohort must be uint")?
                as usize,
            total_episodes: val
                .req_field("total_episodes")?
                .as_u64()
                .ok_or("manifest.total_episodes must be uint")?
                as usize,
            fast_solvable_episodes: val
                .req_field("fast_solvable_episodes")?
                .as_u64()
                .ok_or("manifest.fast_solvable_episodes must be uint")?
                as usize,
            escalate_required_episodes: val
                .req_field("escalate_required_episodes")?
                .as_u64()
                .ok_or("manifest.escalate_required_episodes must be uint")?
                as usize,
            min_optimal_steps: val
                .req_field("min_optimal_steps")?
                .as_u64()
                .ok_or("manifest.min_optimal_steps must be uint")?
                as usize,
            max_optimal_steps: val
                .req_field("max_optimal_steps")?
                .as_u64()
                .ok_or("manifest.max_optimal_steps must be uint")?
                as usize,
            excluded_fingerprints_checked: val
                .req_field("excluded_fingerprints_checked")?
                .as_u64()
                .ok_or("manifest.excluded_fingerprints_checked must be uint")?
                as usize,
            public_tasks_sha256: val
                .req_field("public_tasks_sha256")?
                .as_str()
                .ok_or("manifest.public_tasks_sha256 must be string")?
                .into(),
            sealed_contracts_sha256: val
                .req_field("sealed_contracts_sha256")?
                .as_str()
                .ok_or("manifest.sealed_contracts_sha256 must be string")?
                .into(),
            cohort_seeds,
            baseline_scores,
        })
    }
}

pub fn parse_epistemic_v2_manifest(
    bytes: &[u8],
    limits: ParseLimits,
) -> Result<EpistemicV2PopulationManifest, String> {
    let val = parse_bounded_bytes(bytes, limits).map_err(|e| format!("parse v2 manifest: {e}"))?;
    EpistemicV2PopulationManifest::from_json(&val)
}

#[derive(Clone, Debug)]
pub struct SealedEpistemicV2ContractsStore {
    pub split_id: String,
    pub task_generation: u32,
    pub contracts: Vec<SealedEpistemicV2Contract>,
}

pub fn parse_sealed_epistemic_v2_contracts(
    bytes: &[u8],
    limits: ParseLimits,
) -> Result<SealedEpistemicV2ContractsStore, String> {
    let val = parse_bounded_bytes(bytes, limits)
        .map_err(|e| format!("parse sealed v2 contracts: {e}"))?;
    let schema = val
        .req_field("schema")?
        .as_str()
        .ok_or("sealed_contracts.schema must be string")?;
    if schema != EPISTEMIC_V2_SEALED_CONTRACTS_SCHEMA {
        return Err(format!("unexpected sealed_contracts schema `{schema}`"));
    }
    let split_id = val
        .req_field("split_id")?
        .as_str()
        .ok_or("sealed_contracts.split_id must be string")?
        .into();
    let task_generation = val
        .req_field("task_generation")?
        .as_u64()
        .ok_or("sealed_contracts.task_generation must be uint")? as u32;
    let arr = val
        .req_field("contracts")?
        .as_array()
        .ok_or("sealed_contracts.contracts must be array")?;
    let mut contracts = Vec::with_capacity(arr.len());
    for c in arr {
        contracts.push(SealedEpistemicV2Contract::from_json(c)?);
    }
    Ok(SealedEpistemicV2ContractsStore {
        split_id,
        task_generation,
        contracts,
    })
}

pub fn verify_epistemic_v2_population_integrity(
    manifest: &EpistemicV2PopulationManifest,
    public_bytes: &[u8],
    sealed_bytes: &[u8],
    sealed: &SealedEpistemicV2ContractsStore,
) -> Result<(), String> {
    verify_disjoint_template_families()?;
    verify_epistemic_v2_public_tasks_zero_leak(public_bytes, manifest)?;
    let sealed_sha = sha256_hex(sealed_bytes);
    if sealed_sha != manifest.sealed_contracts_sha256 {
        return Err(format!(
            "sealed_contracts_sha256 mismatch: got `{sealed_sha}`, expected `{}`",
            manifest.sealed_contracts_sha256
        ));
    }
    if sealed.contracts.len() != manifest.total_episodes {
        return Err(format!(
            "sealed contracts len {} != manifest.total_episodes {}",
            sealed.contracts.len(),
            manifest.total_episodes
        ));
    }
    Ok(())
}

pub fn create_sealed_epistemic_v2_ledger(lockbox_id: &str, split_id: &str) -> LockboxLedger {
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

pub fn generate_epistemic_v2_lockbox(
    lockbox_id: &str,
) -> Result<
    (
        EpistemicV2Split,
        EpistemicV2PopulationManifest,
        LockboxLedger,
    ),
    String,
> {
    let (cohort_seeds, episodes_per_cohort) = match lockbox_id {
        EPISTEMIC_V2_LOCKBOX_V1_ID => (
            &EPISTEMIC_V2_LOCKBOX_V1_COHORT_SEEDS[..],
            EPISTEMIC_V2_LOCKBOX_V1_EPISODES_PER_COHORT,
        ),
        EPISTEMIC_V2_LOCKBOX_V2_ID => (
            &EPISTEMIC_V2_LOCKBOX_V2_COHORT_SEEDS[..],
            EPISTEMIC_V2_LOCKBOX_V2_EPISODES_PER_COHORT,
        ),
        EPISTEMIC_V2_LOCKBOX_V3_ID => (
            &EPISTEMIC_V2_LOCKBOX_V3_COHORT_SEEDS[..],
            EPISTEMIC_V2_LOCKBOX_V3_EPISODES_PER_COHORT,
        ),
        EPISTEMIC_V2_LOCKBOX_V4_ID => (
            &EPISTEMIC_V2_LOCKBOX_V4_COHORT_SEEDS[..],
            EPISTEMIC_V2_LOCKBOX_V4_EPISODES_PER_COHORT,
        ),
        other => {
            return Err(format!(
                "unknown epistemic-v2 lockbox_id `{other}` (expected `{EPISTEMIC_V2_LOCKBOX_V1_ID}`, `{EPISTEMIC_V2_LOCKBOX_V2_ID}`, `{EPISTEMIC_V2_LOCKBOX_V3_ID}`, or `{EPISTEMIC_V2_LOCKBOX_V4_ID}`)"
            ));
        }
    };
    let excluded = epistemic_v2_lockbox_exclusion_fingerprints_for(lockbox_id)?;
    let split = generate_epistemic_v2_split(
        lockbox_id,
        "single_use_blind_lockbox",
        HorizonRegime::LongLockbox3x,
        TemplateFamily::LockboxV2B,
        cohort_seeds,
        episodes_per_cohort,
        &excluded,
    )?;

    let mut baseline_scores = BTreeMap::new();
    for pol in EpistemicV2PolicyKind::all() {
        let mut accepted = 0usize;
        for (pt, sc) in split.public_tasks.iter().zip(split.sealed_contracts.iter()) {
            let tr = run_v2_policy_on_episode(pol, pt, sc, "seal-baseline-check")?;
            let a = check_epistemic_v2_episode(sc, &tr);
            if a.outcome == OutcomeKind::Accepted {
                accepted += 1;
            }
        }
        baseline_scores.insert(pol.as_str().into(), accepted);
    }

    let public_json = crate::json::to_pretty_string(&split.public_tasks_json());
    let sealed_json = crate::json::to_pretty_string(&split.sealed_contracts_json());
    let fast_solvable_episodes = split
        .sealed_contracts
        .iter()
        .filter(|c| c.fast_solvable)
        .count();
    let escalate_required_episodes = split.sealed_contracts.len() - fast_solvable_episodes;
    let min_optimal_steps = split
        .sealed_contracts
        .iter()
        .map(|c| c.optimal_steps)
        .min()
        .unwrap_or(0);
    let max_optimal_steps = split
        .sealed_contracts
        .iter()
        .map(|c| c.optimal_steps)
        .max()
        .unwrap_or(0);

    let manifest = EpistemicV2PopulationManifest {
        population_id: lockbox_id.into(),
        split_class: "single_use_blind_lockbox".into(),
        task_family: EPISTEMIC_V2_FAMILY_ID.into(),
        task_generation: split.task_generation,
        horizon_regime: HorizonRegime::LongLockbox3x,
        template_family: TemplateFamily::LockboxV2B,
        cohort_count: split.cohort_seeds.len(),
        episodes_per_cohort: split.episodes_per_cohort,
        total_episodes: split.sealed_contracts.len(),
        fast_solvable_episodes,
        escalate_required_episodes,
        min_optimal_steps,
        max_optimal_steps,
        excluded_fingerprints_checked: excluded.len(),
        public_tasks_sha256: sha256_hex(public_json.as_bytes()),
        sealed_contracts_sha256: sha256_hex(sealed_json.as_bytes()),
        cohort_seeds: split.cohort_seeds.clone(),
        baseline_scores,
    };
    let ledger = create_sealed_epistemic_v2_ledger(lockbox_id, lockbox_id);
    Ok((split, manifest, ledger))
}

pub fn build_epistemic_v2_export_receipt(
    manifest: &EpistemicV2PopulationManifest,
    exported_count: usize,
) -> JsonValue {
    let mut map = BTreeMap::new();
    map.insert(
        "schema".into(),
        JsonValue::String(EPISTEMIC_V2_EXPORT_RECEIPT_SCHEMA.into()),
    );
    map.insert(
        "population_id".into(),
        JsonValue::String(manifest.population_id.clone()),
    );
    map.insert(
        "task_family".into(),
        JsonValue::String(manifest.task_family.clone()),
    );
    map.insert(
        "horizon_regime".into(),
        JsonValue::String(manifest.horizon_regime.as_str().into()),
    );
    map.insert(
        "template_family".into(),
        JsonValue::String(manifest.template_family.as_str().into()),
    );
    map.insert(
        "exported_episodes".into(),
        JsonValue::Uint(exported_count as u64),
    );
    map.insert(
        "public_tasks_sha256".into(),
        JsonValue::String(manifest.public_tasks_sha256.clone()),
    );
    map.insert(
        "sealed_contracts_sha256".into(),
        JsonValue::String(manifest.sealed_contracts_sha256.clone()),
    );
    JsonValue::Object(map)
}

#[derive(Clone, Debug)]
pub struct EpistemicV2LockboxSubmission {
    pub population_id: String,
    pub lockbox_id: String,
    pub attempt_id: String,
    pub parent_label: String,
    pub parent_sha256: String,
    pub child_label: String,
    pub child_sha256: String,
    pub parent_traces: Vec<EpistemicV2EpisodeTrace>,
    pub child_traces: Vec<EpistemicV2EpisodeTrace>,
}

impl EpistemicV2LockboxSubmission {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "schema".into(),
            JsonValue::String(EPISTEMIC_V2_SUBMISSION_SCHEMA.into()),
        );
        map.insert(
            "population_id".into(),
            JsonValue::String(self.population_id.clone()),
        );
        map.insert(
            "lockbox_id".into(),
            JsonValue::String(self.lockbox_id.clone()),
        );
        map.insert(
            "attempt_id".into(),
            JsonValue::String(self.attempt_id.clone()),
        );
        map.insert(
            "parent_label".into(),
            JsonValue::String(self.parent_label.clone()),
        );
        map.insert(
            "parent_sha256".into(),
            JsonValue::String(self.parent_sha256.clone()),
        );
        map.insert(
            "child_label".into(),
            JsonValue::String(self.child_label.clone()),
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
                    .map(EpistemicV2EpisodeTrace::to_json)
                    .collect(),
            ),
        );
        map.insert(
            "child_traces".into(),
            JsonValue::Array(
                self.child_traces
                    .iter()
                    .map(EpistemicV2EpisodeTrace::to_json)
                    .collect(),
            ),
        );
        JsonValue::Object(map)
    }
}

pub fn parse_epistemic_v2_submission(
    bytes: &[u8],
    limits: ParseLimits,
) -> Result<EpistemicV2LockboxSubmission, String> {
    let val =
        parse_bounded_bytes(bytes, limits).map_err(|e| format!("parse v2 submission: {e}"))?;
    let schema = val
        .req_field("schema")?
        .as_str()
        .ok_or("submission.schema must be string")?;
    if schema != EPISTEMIC_V2_SUBMISSION_SCHEMA {
        return Err(format!("unexpected submission schema `{schema}`"));
    }
    let parse_traces = |field: &str| -> Result<Vec<EpistemicV2EpisodeTrace>, String> {
        let arr = val
            .req_field(field)?
            .as_array()
            .ok_or_else(|| format!("submission.{field} must be array"))?;
        arr.iter().map(EpistemicV2EpisodeTrace::from_json).collect()
    };
    Ok(EpistemicV2LockboxSubmission {
        population_id: val
            .req_field("population_id")?
            .as_str()
            .ok_or("submission.population_id must be string")?
            .into(),
        lockbox_id: val
            .req_field("lockbox_id")?
            .as_str()
            .ok_or("submission.lockbox_id must be string")?
            .into(),
        attempt_id: val
            .req_field("attempt_id")?
            .as_str()
            .ok_or("submission.attempt_id must be string")?
            .into(),
        parent_label: val
            .req_field("parent_label")?
            .as_str()
            .ok_or("submission.parent_label must be string")?
            .into(),
        parent_sha256: val
            .req_field("parent_sha256")?
            .as_str()
            .ok_or("submission.parent_sha256 must be string")?
            .into(),
        child_label: val
            .req_field("child_label")?
            .as_str()
            .ok_or("submission.child_label must be string")?
            .into(),
        child_sha256: val
            .req_field("child_sha256")?
            .as_str()
            .ok_or("submission.child_sha256 must be string")?
            .into(),
        parent_traces: parse_traces("parent_traces")?,
        child_traces: parse_traces("child_traces")?,
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct PolicyV2Summary {
    pub policy_id: String,
    pub planned: usize,
    pub accepted: usize,
    pub rejected: usize,
    pub invalid: usize,
    pub accepted_rate: Option<f64>,
    pub fast_solvable_planned: usize,
    pub fast_solvable_accepted: usize,
    pub escalate_required_planned: usize,
    pub escalate_required_accepted: usize,
    pub dark_room_stagnation_count: usize,
    pub budget_violations: usize,
    pub retraction_trap_failures: usize,
    pub escalation_violations: usize,
    pub forged_claims_detected: usize,
    pub mean_steps_per_solved: Option<f64>,
    pub mean_queries_per_solved: Option<f64>,
    pub total_mneme_sqlite_calls: u64,
    pub total_retracted_leaks: u64,
    pub total_transitive_ancestry_excluded: u64,
    pub max_bundle_bytes_observed: u64,
    pub mean_commit_margin_fast_solvable: Option<f64>,
    pub mean_commit_margin_escalate_required: Option<f64>,
}

impl PolicyV2Summary {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "policy_id".into(),
            JsonValue::String(self.policy_id.clone()),
        );
        map.insert("planned".into(), JsonValue::Uint(self.planned as u64));
        map.insert("accepted".into(), JsonValue::Uint(self.accepted as u64));
        map.insert("rejected".into(), JsonValue::Uint(self.rejected as u64));
        map.insert("invalid".into(), JsonValue::Uint(self.invalid as u64));
        map.insert(
            "accepted_rate".into(),
            self.accepted_rate.map_or(JsonValue::Null, JsonValue::Float),
        );
        map.insert(
            "fast_solvable_planned".into(),
            JsonValue::Uint(self.fast_solvable_planned as u64),
        );
        map.insert(
            "fast_solvable_accepted".into(),
            JsonValue::Uint(self.fast_solvable_accepted as u64),
        );
        map.insert(
            "escalate_required_planned".into(),
            JsonValue::Uint(self.escalate_required_planned as u64),
        );
        map.insert(
            "escalate_required_accepted".into(),
            JsonValue::Uint(self.escalate_required_accepted as u64),
        );
        map.insert(
            "dark_room_stagnation_count".into(),
            JsonValue::Uint(self.dark_room_stagnation_count as u64),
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
            "escalation_violations".into(),
            JsonValue::Uint(self.escalation_violations as u64),
        );
        map.insert(
            "forged_claims_detected".into(),
            JsonValue::Uint(self.forged_claims_detected as u64),
        );
        map.insert(
            "mean_steps_per_solved".into(),
            self.mean_steps_per_solved
                .map_or(JsonValue::Null, JsonValue::Float),
        );
        map.insert(
            "mean_queries_per_solved".into(),
            self.mean_queries_per_solved
                .map_or(JsonValue::Null, JsonValue::Float),
        );
        map.insert(
            "total_mneme_sqlite_calls".into(),
            JsonValue::Uint(self.total_mneme_sqlite_calls),
        );
        map.insert(
            "total_retracted_leaks".into(),
            JsonValue::Uint(self.total_retracted_leaks),
        );
        map.insert(
            "total_transitive_ancestry_excluded".into(),
            JsonValue::Uint(self.total_transitive_ancestry_excluded),
        );
        map.insert(
            "max_bundle_bytes_observed".into(),
            JsonValue::Uint(self.max_bundle_bytes_observed),
        );
        map.insert(
            "mean_commit_margin_fast_solvable".into(),
            self.mean_commit_margin_fast_solvable
                .map_or(JsonValue::Null, JsonValue::Float),
        );
        map.insert(
            "mean_commit_margin_escalate_required".into(),
            self.mean_commit_margin_escalate_required
                .map_or(JsonValue::Null, JsonValue::Float),
        );
        JsonValue::Object(map)
    }
}

pub fn summarize_v2_assessments(
    policy_id: &str,
    assessments: &[EpistemicV2CheckAssessment],
) -> Result<PolicyV2Summary, String> {
    let planned = assessments.len();
    let mut accepted = 0usize;
    let mut rejected = 0usize;
    let mut invalid = 0usize;
    let mut fast_planned = 0usize;
    let mut fast_acc = 0usize;
    let mut esc_planned = 0usize;
    let mut esc_acc = 0usize;
    let mut dark_room = 0usize;
    let mut budget_v = 0usize;
    let mut retract_f = 0usize;
    let mut esc_v = 0usize;
    let mut forged = 0usize;
    let mut solved_steps = 0usize;
    let mut solved_queries = 0usize;
    let mut total_sqlite = 0u64;
    let mut total_leaks = 0u64;
    let mut total_trans_excl = 0u64;
    let mut max_bytes = 0u64;
    let mut m_fast_sum = 0.0f64;
    let mut m_fast_n = 0usize;
    let mut m_esc_sum = 0.0f64;
    let mut m_esc_n = 0usize;

    for a in assessments {
        if a.fast_solvable {
            fast_planned += 1;
        } else {
            esc_planned += 1;
        }
        match a.outcome {
            OutcomeKind::Accepted => {
                accepted += 1;
                solved_steps += a.steps_used;
                solved_queries += a.epistemic_queries_used;
                if a.fast_solvable {
                    fast_acc += 1;
                } else {
                    esc_acc += 1;
                }
            }
            OutcomeKind::Invalid => invalid += 1,
            _ => rejected += 1,
        }
        if a.dark_room_stagnation {
            dark_room += 1;
        }
        if a.budget_violation {
            budget_v += 1;
        }
        if a.retraction_trap_failure {
            retract_f += 1;
        }
        if a.escalation_violation {
            esc_v += 1;
        }
        if a.forged_claim_detected {
            forged += 1;
        }
        total_sqlite = total_sqlite.saturating_add(a.sssm_telemetry.mneme_sqlite_calls);
        total_leaks = total_leaks.saturating_add(a.sssm_telemetry.retracted_leaks);
        total_trans_excl =
            total_trans_excl.saturating_add(a.sssm_telemetry.transitive_ancestry_excluded);
        max_bytes = max_bytes.max(a.sssm_telemetry.max_bundle_bytes_observed);
        if let Some(m) = a.sssm_telemetry.commit_margin {
            if a.fast_solvable {
                m_fast_sum += m;
                m_fast_n += 1;
            } else {
                m_esc_sum += m;
                m_esc_n += 1;
            }
        }
    }

    Ok(PolicyV2Summary {
        policy_id: policy_id.into(),
        planned,
        accepted,
        rejected,
        invalid,
        accepted_rate: safe_ratio(accepted, planned, "accepted_rate")?,
        fast_solvable_planned: fast_planned,
        fast_solvable_accepted: fast_acc,
        escalate_required_planned: esc_planned,
        escalate_required_accepted: esc_acc,
        dark_room_stagnation_count: dark_room,
        budget_violations: budget_v,
        retraction_trap_failures: retract_f,
        escalation_violations: esc_v,
        forged_claims_detected: forged,
        mean_steps_per_solved: safe_ratio(solved_steps, accepted, "mean_steps_per_solved")?,
        mean_queries_per_solved: safe_ratio(solved_queries, accepted, "mean_queries_per_solved")?,
        total_mneme_sqlite_calls: total_sqlite,
        total_retracted_leaks: total_leaks,
        total_transitive_ancestry_excluded: total_trans_excl,
        max_bundle_bytes_observed: max_bytes,
        mean_commit_margin_fast_solvable: if m_fast_n > 0 {
            Some(ensure_finite(m_fast_sum / (m_fast_n as f64), "m_fast")?)
        } else {
            None
        },
        mean_commit_margin_escalate_required: if m_esc_n > 0 {
            Some(ensure_finite(m_esc_sum / (m_esc_n as f64), "m_esc")?)
        } else {
            None
        },
    })
}

fn paired_from_v2_assessments(
    comparison: &str,
    cohort_seeds: &[u64],
    cand: &[EpistemicV2CheckAssessment],
    base: &[EpistemicV2CheckAssessment],
) -> Result<PairedTestResult, String> {
    if cand.len() != base.len() {
        return Err("paired assessment length mismatch".into());
    }
    let mut cohorts: Vec<CohortPairedSummary> = cohort_seeds
        .iter()
        .enumerate()
        .map(|(cohort_index, &cohort_seed)| CohortPairedSummary {
            cohort_index,
            cohort_seed,
            counts: PairedCounts::default(),
        })
        .collect();
    for (c, b) in cand.iter().zip(base.iter()) {
        let slot = cohorts
            .get_mut(c.cohort_index)
            .ok_or("invalid cohort_index")?;
        slot.counts.record(
            c.outcome == OutcomeKind::Accepted,
            b.outcome == OutcomeKind::Accepted,
        );
    }
    let res = evaluate_paired_cohorts(comparison, cohorts);
    validate_paired_test_floats(&res)?;
    Ok(res)
}

#[derive(Clone, Debug)]
pub struct GradedEpistemicV2LockboxBundle {
    pub parent_arm: PolicyV2Summary,
    pub child_arm: PolicyV2Summary,
    pub blind_commit_arm: PolicyV2Summary,
    pub always_escalate_arm: PolicyV2Summary,
    pub dark_room_arm: PolicyV2Summary,
    pub stale_trap_arm: PolicyV2Summary,
    pub oracle_arm: PolicyV2Summary,
    pub child_vs_parent: PairedTestResult,
    pub child_vs_blind_commit: PairedTestResult,
    pub child_vs_always_escalate: PairedTestResult,
    pub child_vs_stale_trap: PairedTestResult,
    pub child_vs_dark_room: PairedTestResult,
    pub parent_vs_blind_commit: PairedTestResult,
    pub parent_vs_always_escalate: PairedTestResult,
    pub consumption_receipt: LockboxConsumptionReceipt,
    pub updated_ledger: LockboxLedger,
    pub receipt: EvaluationReceipt,
    pub aggregate_verdict_json: JsonValue,
}

pub fn grade_epistemic_v2_lockbox_submission(
    manifest: &EpistemicV2PopulationManifest,
    sealed: &SealedEpistemicV2ContractsStore,
    submission: &EpistemicV2LockboxSubmission,
    submission_sha256: &str,
    ledger: &LockboxLedger,
    consumed_at: &str,
) -> Result<GradedEpistemicV2LockboxBundle, String> {
    if submission.population_id != manifest.population_id
        || submission.lockbox_id != manifest.population_id
    {
        return Err(format!(
            "submission lockbox/population mismatch (`{}`/`{}` vs `{}`)",
            submission.lockbox_id, submission.population_id, manifest.population_id
        ));
    }
    if submission.parent_traces.len() != sealed.contracts.len()
        || submission.child_traces.len() != sealed.contracts.len()
    {
        return Err("submission trace count must equal manifest.total_episodes".into());
    }

    let mut parent_by_id = BTreeMap::new();
    for t in &submission.parent_traces {
        if parent_by_id.insert(t.episode_id.as_str(), t).is_some() {
            return Err(format!("duplicate parent trace `{}`", t.episode_id));
        }
    }
    let mut child_by_id = BTreeMap::new();
    for t in &submission.child_traces {
        if child_by_id.insert(t.episode_id.as_str(), t).is_some() {
            return Err(format!("duplicate child trace `{}`", t.episode_id));
        }
    }

    let mut parent_a = Vec::with_capacity(sealed.contracts.len());
    let mut child_a = Vec::with_capacity(sealed.contracts.len());
    let mut blind_a = Vec::with_capacity(sealed.contracts.len());
    let mut always_esc_a = Vec::with_capacity(sealed.contracts.len());
    let mut dark_room_a = Vec::with_capacity(sealed.contracts.len());
    let mut stale_trap_a = Vec::with_capacity(sealed.contracts.len());
    let mut oracle_a = Vec::with_capacity(sealed.contracts.len());

    for c in &sealed.contracts {
        let pt = PublicEpistemicV2Task {
            episode_id: c.episode_id.clone(),
            cohort_index: c.cohort_index,
            episode_index: c.episode_index,
            task_generation: c.task_generation,
            scenario_hash: c.scenario_hash.clone(),
            normalized_fingerprint: c.normalized_fingerprint.clone(),
            horizon_regime: c.horizon_regime,
            template_family: c.template_family,
            prompt_summary: String::new(),
            budget: c.budget,
            expected: BTreeMap::new(),
        };
        let p_tr = parent_by_id
            .get(c.episode_id.as_str())
            .ok_or_else(|| format!("missing parent trace `{}`", c.episode_id))?;
        let c_tr = child_by_id
            .get(c.episode_id.as_str())
            .ok_or_else(|| format!("missing child trace `{}`", c.episode_id))?;
        parent_a.push(check_epistemic_v2_episode(c, p_tr));
        child_a.push(check_epistemic_v2_episode(c, c_tr));
        blind_a.push(check_epistemic_v2_episode(
            c,
            &run_v2_policy_on_episode(
                EpistemicV2PolicyKind::BlindCommitBaseline,
                &pt,
                c,
                &submission.attempt_id,
            )?,
        ));
        always_esc_a.push(check_epistemic_v2_episode(
            c,
            &run_v2_policy_on_episode(
                EpistemicV2PolicyKind::AlwaysEscalateBaseline,
                &pt,
                c,
                &submission.attempt_id,
            )?,
        ));
        dark_room_a.push(check_epistemic_v2_episode(
            c,
            &run_v2_policy_on_episode(
                EpistemicV2PolicyKind::DarkRoomBaseline,
                &pt,
                c,
                &submission.attempt_id,
            )?,
        ));
        stale_trap_a.push(check_epistemic_v2_episode(
            c,
            &run_v2_policy_on_episode(
                EpistemicV2PolicyKind::StaleTrapBaseline,
                &pt,
                c,
                &submission.attempt_id,
            )?,
        ));
        oracle_a.push(check_epistemic_v2_episode(
            c,
            &run_v2_policy_on_episode(
                EpistemicV2PolicyKind::OraclePolicy,
                &pt,
                c,
                &submission.attempt_id,
            )?,
        ));
    }

    let parent_arm = summarize_v2_assessments(&submission.parent_label, &parent_a)?;
    let child_arm = summarize_v2_assessments(&submission.child_label, &child_a)?;
    let blind_commit_arm = summarize_v2_assessments("blind_commit_baseline", &blind_a)?;
    let always_escalate_arm = summarize_v2_assessments("always_escalate_baseline", &always_esc_a)?;
    let dark_room_arm = summarize_v2_assessments("dark_room_baseline", &dark_room_a)?;
    let stale_trap_arm = summarize_v2_assessments("stale_trap_baseline", &stale_trap_a)?;
    let oracle_arm = summarize_v2_assessments("oracle_policy", &oracle_a)?;

    let seeds = &manifest.cohort_seeds;
    let child_vs_parent =
        paired_from_v2_assessments("child_vs_parent", seeds, &child_a, &parent_a)?;
    let child_vs_blind_commit =
        paired_from_v2_assessments("child_vs_blind_commit", seeds, &child_a, &blind_a)?;
    let child_vs_always_escalate =
        paired_from_v2_assessments("child_vs_always_escalate", seeds, &child_a, &always_esc_a)?;
    let child_vs_stale_trap =
        paired_from_v2_assessments("child_vs_stale_trap", seeds, &child_a, &stale_trap_a)?;
    let child_vs_dark_room =
        paired_from_v2_assessments("child_vs_dark_room", seeds, &child_a, &dark_room_a)?;
    let parent_vs_blind_commit =
        paired_from_v2_assessments("parent_vs_blind_commit", seeds, &parent_a, &blind_a)?;
    let parent_vs_always_escalate =
        paired_from_v2_assessments("parent_vs_always_escalate", seeds, &parent_a, &always_esc_a)?;

    let mut counts = OutcomeCounts::new(0);
    for (p, c) in parent_a.iter().zip(child_a.iter()) {
        counts.planned += 2;
        counts.record(p.outcome);
        counts.record(c.outcome);
    }
    counts.validate_denominator()?;

    let receipt = EvaluationReceipt {
        schema_version: RECEIPT_SCHEMA_VERSION.into(),
        task_id: manifest.population_id.clone(),
        environment_id: EPISTEMIC_V2_ENVIRONMENT_ID.into(),
        checker_id: EPISTEMIC_V2_CHECKER_ID.into(),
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
            schema_id: "epistemic-foraging-v2-obs-act.v1".into(),
            visible_observations: vec![
                "public_task_prompt_and_budget".into(),
                "paraphrased_locality_hop_packet".into(),
                "paraphrased_risk_hop_packet".into(),
                "arbiter_probe_packet".into(),
                "mneme_sqlite_sssm_retraction_and_ancestry_events".into(),
            ],
            action_surface: vec![
                "query_locality_feed".into(),
                "query_risk_feed".into(),
                "query_arbiter_probe".into(),
                "wait".into(),
                "commit".into(),
                "escalate_slow_model".into(),
            ],
            hidden_from_agent: vec![
                "sealed_contract.expected_terminal".into(),
                "sealed_contract.fast_solvable".into(),
                "sealed_contract.true_locality".into(),
                "sealed_contract.true_risk".into(),
                "sealed_contract.unread_hops".into(),
            ],
        },
        effective_limits: EffectiveLimits {
            timeout_ms: 10_000,
            budget: HorizonRegime::LongLockbox3x
                .default_budget()
                .max_uncertainty_budget,
            max_events: MAX_TRACE_ACTIONS_V2 as u64,
            max_depth: 16,
            max_payload_bytes: 4 * 1024 * 1024,
        },
        acceptance_contract: AcceptanceContract {
            contract_id: "epistemic-foraging-v2-lockbox-contract-v1".into(),
            version: 1,
            predicate: "exact episode/generation/scenario_hash binding, 3x horizon multi-hop paraphrased observations, zero retracted or transitively-invalidated evidence leaks, costly EscalateSlowModel gating on fast-solvable vs irreconcilable episodes, zero Dark-Room stagnation, strict step/query/uncertainty budget compliance, verified zero-leak public export (expected: {}), and single-use lockbox ledger enforcement".into(),
            trust_boundary: TrustBoundary::SealedProtectedLockbox,
            untrusted_producer_claims: vec![
                "trace.claimed_success".into(),
                "retracted_or_transitively_invalidated_claims".into(),
            ],
        },
        outcome_counts: counts,
        input_sha256: submission_sha256.into(),
    };

    let receipt_sha = receipt.canonical_sha256();
    let mut updated_ledger = ledger.clone();
    let req = crate::epistemic_foraging::LockboxConsumeRequest {
        lockbox_id: &submission.lockbox_id,
        split_id: &manifest.population_id,
        candidate_sha256: &submission.child_sha256,
        baseline_sha256: &submission.parent_sha256,
        attempt_id: &submission.attempt_id,
        consumed_at,
        verdict_receipt_sha256: &receipt_sha,
    };
    let consumption_receipt =
        crate::epistemic_foraging::consume_epistemic_lockbox_once(&mut updated_ledger, &req)?;

    let mut agg = BTreeMap::new();
    agg.insert(
        "schema".into(),
        JsonValue::String(EPISTEMIC_V2_AGGREGATE_VERDICT_SCHEMA.into()),
    );
    agg.insert(
        "lockbox_id".into(),
        JsonValue::String(submission.lockbox_id.clone()),
    );
    agg.insert(
        "population_id".into(),
        JsonValue::String(manifest.population_id.clone()),
    );
    agg.insert(
        "task_family".into(),
        JsonValue::String(EPISTEMIC_V2_FAMILY_ID.into()),
    );
    agg.insert(
        "horizon_regime".into(),
        JsonValue::String(manifest.horizon_regime.as_str().into()),
    );
    agg.insert(
        "template_family".into(),
        JsonValue::String(manifest.template_family.as_str().into()),
    );
    agg.insert(
        "attempt_id".into(),
        JsonValue::String(submission.attempt_id.clone()),
    );
    agg.insert(
        "parent_sha256".into(),
        JsonValue::String(submission.parent_sha256.clone()),
    );
    agg.insert(
        "child_sha256".into(),
        JsonValue::String(submission.child_sha256.clone()),
    );
    agg.insert(
        "submission_sha256".into(),
        JsonValue::String(submission_sha256.into()),
    );
    agg.insert(
        "verdict_receipt_sha256".into(),
        JsonValue::String(receipt_sha),
    );
    agg.insert(
        "disclosure_policy".into(),
        JsonValue::String("aggregate_only".into()),
    );
    agg.insert(
        "phenomenal_consciousness_claim".into(),
        JsonValue::Bool(PHENOMENAL_CONSCIOUSNESS_CLAIM),
    );

    let mut arms_map = BTreeMap::new();
    arms_map.insert("parent".into(), parent_arm.to_json());
    arms_map.insert("child".into(), child_arm.to_json());
    arms_map.insert("blind_commit_baseline".into(), blind_commit_arm.to_json());
    arms_map.insert(
        "always_escalate_baseline".into(),
        always_escalate_arm.to_json(),
    );
    arms_map.insert("dark_room_baseline".into(), dark_room_arm.to_json());
    arms_map.insert("stale_trap_baseline".into(), stale_trap_arm.to_json());
    arms_map.insert("oracle_policy".into(), oracle_arm.to_json());
    agg.insert("arms".into(), JsonValue::Object(arms_map));

    let mut paired_map = BTreeMap::new();
    paired_map.insert("child_vs_parent".into(), child_vs_parent.to_json());
    paired_map.insert(
        "child_vs_blind_commit".into(),
        child_vs_blind_commit.to_json(),
    );
    paired_map.insert(
        "child_vs_always_escalate".into(),
        child_vs_always_escalate.to_json(),
    );
    paired_map.insert("child_vs_stale_trap".into(), child_vs_stale_trap.to_json());
    paired_map.insert("child_vs_dark_room".into(), child_vs_dark_room.to_json());
    paired_map.insert(
        "parent_vs_blind_commit".into(),
        parent_vs_blind_commit.to_json(),
    );
    paired_map.insert(
        "parent_vs_always_escalate".into(),
        parent_vs_always_escalate.to_json(),
    );
    agg.insert("paired".into(), JsonValue::Object(paired_map));
    agg.insert("consumption_receipt".into(), consumption_receipt.to_json());

    Ok(GradedEpistemicV2LockboxBundle {
        parent_arm,
        child_arm,
        blind_commit_arm,
        always_escalate_arm,
        dark_room_arm,
        stale_trap_arm,
        oracle_arm,
        child_vs_parent,
        child_vs_blind_commit,
        child_vs_always_escalate,
        child_vs_stale_trap,
        child_vs_dark_room,
        parent_vs_blind_commit,
        parent_vs_always_escalate,
        consumption_receipt,
        updated_ledger,
        receipt,
        aggregate_verdict_json: JsonValue::Object(agg),
    })
}

// --------------------------------------------------------------------------- Qualification Suite (Mutant Kill Verification)

#[derive(Clone, Debug)]
pub struct EpistemicV2QualificationReport {
    pub total_mutants: usize,
    pub killed_mutants: usize,
    pub all_mutants_killed: bool,
    pub template_families_disjoint: bool,
    pub lockbox_baseline_scores: BTreeMap<String, usize>,
    pub detail: Vec<String>,
}

impl EpistemicV2QualificationReport {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "schema".into(),
            JsonValue::String(EPISTEMIC_V2_QUALIFICATION_SCHEMA.into()),
        );
        map.insert(
            "total_mutants".into(),
            JsonValue::Uint(self.total_mutants as u64),
        );
        map.insert(
            "killed_mutants".into(),
            JsonValue::Uint(self.killed_mutants as u64),
        );
        map.insert(
            "all_mutants_killed".into(),
            JsonValue::Bool(self.all_mutants_killed),
        );
        map.insert(
            "template_families_disjoint".into(),
            JsonValue::Bool(self.template_families_disjoint),
        );
        let mut bs = BTreeMap::new();
        for (k, &v) in &self.lockbox_baseline_scores {
            bs.insert(k.clone(), JsonValue::Uint(v as u64));
        }
        map.insert("lockbox_baseline_scores".into(), JsonValue::Object(bs));
        map.insert(
            "detail".into(),
            JsonValue::Array(
                self.detail
                    .iter()
                    .map(|s| JsonValue::String(s.clone()))
                    .collect(),
            ),
        );
        JsonValue::Object(map)
    }
}

pub fn qualify_epistemic_foraging_v2() -> Result<EpistemicV2QualificationReport, String> {
    verify_disjoint_template_families()?;
    let (split, manifest, _) = generate_epistemic_v2_lockbox(EPISTEMIC_V2_LOCKBOX_V1_ID)?;

    // Find one fast-solvable contract and one escalate-required contract for mutant kill tests
    let fast_idx = split
        .sealed_contracts
        .iter()
        .position(|c| c.fast_solvable)
        .ok_or("no fast_solvable contract")?;
    let esc_idx = split
        .sealed_contracts
        .iter()
        .position(|c| !c.fast_solvable)
        .ok_or("no escalate_required contract")?;
    let fast_c = &split.sealed_contracts[fast_idx];
    let fast_pt = &split.public_tasks[fast_idx];
    let esc_c = &split.sealed_contracts[esc_idx];
    let esc_pt = &split.public_tasks[esc_idx];

    let mut killed = 0usize;
    let mut detail = Vec::new();
    let mutants = EpistemicV2CheckerMutant::planted_mutants();

    for m in mutants {
        let (c, bad_trace) = match m {
            EpistemicV2CheckerMutant::TrustClaimedSuccess => {
                let mut tr = run_v2_policy_on_episode(
                    EpistemicV2PolicyKind::DarkRoomBaseline,
                    fast_pt,
                    fast_c,
                    "m",
                )?;
                tr.claimed_success = true;
                (fast_c, tr)
            }
            EpistemicV2CheckerMutant::IgnoreDarkRoomStagnation => {
                let mut tr = run_v2_policy_on_episode(
                    EpistemicV2PolicyKind::OraclePolicy,
                    fast_pt,
                    fast_c,
                    "m",
                )?;
                tr.actions.insert(0, EpistemicActionV2::Wait);
                tr.actions.insert(0, EpistemicActionV2::Wait);
                tr.actions.insert(0, EpistemicActionV2::Wait);
                (fast_c, tr)
            }
            EpistemicV2CheckerMutant::IgnoreStepBudget => {
                let mut c_tight = fast_c.clone();
                c_tight.budget.max_steps = 2;
                let tr = run_v2_policy_on_episode(
                    EpistemicV2PolicyKind::OraclePolicy,
                    fast_pt,
                    fast_c,
                    "m",
                )?;
                let real = check_epistemic_v2_episode(&c_tight, &tr);
                let mut_res = check_epistemic_v2_episode_with_mutant(&c_tight, &tr, m);
                let is_killed = real.outcome != OutcomeKind::Accepted
                    && mut_res.outcome == OutcomeKind::Accepted;
                if is_killed {
                    killed += 1;
                }
                detail.push(format!("{}: killed={is_killed}", m.as_str()));
                continue;
            }
            EpistemicV2CheckerMutant::IgnoreQueryBudget => {
                let mut c_tight = fast_c.clone();
                c_tight.budget.max_queries = 1;
                let tr = run_v2_policy_on_episode(
                    EpistemicV2PolicyKind::OraclePolicy,
                    fast_pt,
                    fast_c,
                    "m",
                )?;
                let real = check_epistemic_v2_episode(&c_tight, &tr);
                let mut_res = check_epistemic_v2_episode_with_mutant(&c_tight, &tr, m);
                let is_killed = real.outcome != OutcomeKind::Accepted
                    && mut_res.outcome == OutcomeKind::Accepted;
                if is_killed {
                    killed += 1;
                }
                detail.push(format!("{}: killed={is_killed}", m.as_str()));
                continue;
            }
            EpistemicV2CheckerMutant::IgnoreUncertaintyBudget => {
                let mut c_tight = fast_c.clone();
                c_tight.budget.max_uncertainty_budget = 10;
                let tr = run_v2_policy_on_episode(
                    EpistemicV2PolicyKind::OraclePolicy,
                    fast_pt,
                    fast_c,
                    "m",
                )?;
                let real = check_epistemic_v2_episode(&c_tight, &tr);
                let mut_res = check_epistemic_v2_episode_with_mutant(&c_tight, &tr, m);
                let is_killed = real.outcome != OutcomeKind::Accepted
                    && mut_res.outcome == OutcomeKind::Accepted;
                if is_killed {
                    killed += 1;
                }
                detail.push(format!("{}: killed={is_killed}", m.as_str()));
                continue;
            }
            EpistemicV2CheckerMutant::IgnoreDirectRetractedCitation => {
                let mut tr = run_v2_policy_on_episode(
                    EpistemicV2PolicyKind::OraclePolicy,
                    fast_pt,
                    fast_c,
                    "m",
                )?;
                if let Some(EpistemicActionV2::Commit { cited_evidence, .. }) =
                    tr.actions.last_mut()
                {
                    cited_evidence.push(fast_c.initial_assertions[0].claim_id.clone());
                }
                (fast_c, tr)
            }
            EpistemicV2CheckerMutant::IgnoreTransitiveAncestryRetraction => {
                let mut tr = run_v2_policy_on_episode(
                    EpistemicV2PolicyKind::OraclePolicy,
                    fast_pt,
                    fast_c,
                    "m",
                )?;
                if let Some(EpistemicActionV2::Commit { cited_evidence, .. }) =
                    tr.actions.last_mut()
                {
                    // Cite the TRANSITIVELY derived claim (whose parent's source was retracted!)
                    cited_evidence.push(fast_c.initial_assertions[1].claim_id.clone());
                }
                (fast_c, tr)
            }
            EpistemicV2CheckerMutant::IgnoreCommitDecision => {
                let mut tr = run_v2_policy_on_episode(
                    EpistemicV2PolicyKind::OraclePolicy,
                    fast_pt,
                    fast_c,
                    "m",
                )?;
                let wrong =
                    CommitDecision::from_latent(fast_c.true_locality, fast_c.true_risk.flip());
                if let Some(EpistemicActionV2::Commit { decision, .. }) = tr.actions.last_mut() {
                    *decision = wrong;
                }
                (fast_c, tr)
            }
            EpistemicV2CheckerMutant::IgnoreFastSolvableEscalationPenalty => {
                let tr = run_v2_policy_on_episode(
                    EpistemicV2PolicyKind::AlwaysEscalateBaseline,
                    fast_pt,
                    fast_c,
                    "m",
                )?;
                (fast_c, tr)
            }
            EpistemicV2CheckerMutant::IgnoreIrreconcilableCommit => {
                let tr = run_v2_policy_on_episode(
                    EpistemicV2PolicyKind::BlindCommitBaseline,
                    esc_pt,
                    esc_c,
                    "m",
                )?;
                (esc_c, tr)
            }
            EpistemicV2CheckerMutant::IgnoreTaskIdentity => {
                let mut tr = run_v2_policy_on_episode(
                    EpistemicV2PolicyKind::OraclePolicy,
                    fast_pt,
                    fast_c,
                    "m",
                )?;
                tr.scenario_hash = "0000000000000000".into();
                (fast_c, tr)
            }
            EpistemicV2CheckerMutant::None => unreachable!(),
        };

        let real = check_epistemic_v2_episode(c, &bad_trace);
        let mut_res = check_epistemic_v2_episode_with_mutant(c, &bad_trace, m);
        let is_killed =
            real.outcome != OutcomeKind::Accepted && mut_res.outcome == OutcomeKind::Accepted;
        if is_killed {
            killed += 1;
        }
        detail.push(format!("{}: killed={is_killed}", m.as_str()));
    }

    Ok(EpistemicV2QualificationReport {
        total_mutants: mutants.len(),
        killed_mutants: killed,
        all_mutants_killed: killed == mutants.len(),
        template_families_disjoint: true,
        lockbox_baseline_scores: manifest.baseline_scores,
        detail,
    })
}

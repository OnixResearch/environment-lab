//! Pure-Rust RSI Lab protected population verification, independent episode checker,
//! adversarial & mutation qualification suite (#2), bounded environment adapter contract (#3),
//! single-use external lockbox enforcement (#5), and aggregate-only paired grading (#10).
//!
//! No filesystem, process, clock, randomness, or network effects live in this module.

use std::collections::{BTreeMap, BTreeSet};

use crate::json::{
    parse_bounded, parse_bounded_bytes, to_canonical_string, JsonError, JsonValue, ParseLimits,
};
use crate::receipt::{
    AcceptanceContract, EffectiveLimits, EvaluationReceipt, ObservationActionSchema, OutcomeCounts,
    OutcomeKind, RevisionPin, TrustBoundary, ENVLAB_REPO, PINNED_RSI_COMMIT, PINNED_RSI_GENERATOR,
    PINNED_RSI_REPO, RECEIPT_SCHEMA_VERSION,
};
use crate::sha256::sha256_hex;
use crate::stats::{evaluate_paired_cohorts, CohortPairedSummary, PairedCounts, PairedTestResult};
use crate::{check as check_route, fixture, Candidate, Task, Verdict};

pub const POPULATION_MANIFEST_SCHEMA: &str = "environment-lab.protected-population-manifest.v1";
pub const PUBLIC_TASKS_SCHEMA: &str = "environment-lab.rsi-public-tasks.v1";
pub const SEALED_CONTRACTS_SCHEMA: &str = "environment-lab.rsi-sealed-contracts.v1";
pub const REFERENCE_TRACES_SCHEMA: &str = "environment-lab.rsi-reference-traces.v1";
pub const SUBMISSION_SCHEMA: &str = "environment-lab.rsi-submission.v1";
pub const LOCKBOX_LEDGER_SCHEMA: &str = "environment-lab.lockbox-ledger.v1";
pub const AGGREGATE_VERDICT_SCHEMA: &str = "environment-lab.rsi-aggregate-verdict.v1";
pub const QUALIFICATION_SCHEMA: &str = "environment-lab.rsi-checker-qualification.v1";
pub const EXPORT_RECEIPT_SCHEMA: &str = "environment-lab.rsi-task-export-receipt.v1";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Condition {
    Multi,
    Solo,
}

impl Condition {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Multi => "multi",
            Self::Solo => "solo",
        }
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "multi" => Ok(Self::Multi),
            "solo" => Ok(Self::Solo),
            other => Err(format!("unknown condition `{other}` (expected multi|solo)")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Subregime {
    RemoteNeeded,
    LocalNeeded,
}

impl Subregime {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RemoteNeeded => "remote_needed",
            Self::LocalNeeded => "local_needed",
        }
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "remote_needed" => Ok(Self::RemoteNeeded),
            "local_needed" => Ok(Self::LocalNeeded),
            other => Err(format!("unknown subregime `{other}`")),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RsiTaskOutcome {
    pub id: String,
    pub assignee: String,
    pub answer: Option<String>,
    pub completions: u64,
    pub cancelled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RsiEpisodeRecord {
    pub scenario_id: String,
    pub cohort_index: usize,
    pub episode_index: usize,
    pub condition: Condition,
    pub seed: u64,
    pub task_generation: u32,
    pub attempt_id: String,
    pub scenario_hash: String,
    pub normalized_parent: String,
    /// Producer claim: NEVER trusted by the independent checker.
    pub claimed_all_correct: bool,
    pub time_ms: u64,
    pub budget_used: u64,
    pub budget_exhausted: bool,
    pub event_cap_hit: bool,
    pub timed_out: bool,
    pub events_ingested: u64,
    pub steps: u64,
    pub messages: u64,
    pub bytes: u64,
    pub tasks: Vec<RsiTaskOutcome>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealedRootTaskContract {
    pub id: String,
    pub multi_assignee: String,
    pub solo_assignee: String,
    pub expected: BTreeMap<String, String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReferenceOutcomes {
    pub rules_multi: bool,
    pub rules_solo: bool,
    pub always_prefer_request_multi: bool,
    pub always_prefer_request_solo: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealedEpisodeContract {
    pub scenario_id: String,
    pub cohort_index: usize,
    pub cohort_seed: u64,
    pub episode_index: usize,
    pub seed: u64,
    pub subregime: Subregime,
    pub task_generation: u32,
    pub scenario_hash: String,
    pub normalized_parent: String,
    pub timeout_ms: u64,
    pub budget: u64,
    pub max_events: u64,
    pub root_tasks: Vec<SealedRootTaskContract>,
    pub reference_outcomes: ReferenceOutcomes,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealedContractsStore {
    pub population_id: String,
    pub producer_repo: String,
    pub producer_commit: String,
    pub generator_version: String,
    pub task_generation: u32,
    pub effective_limits: EffectiveLimits,
    pub contracts: Vec<SealedEpisodeContract>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestEpisodeMeta {
    pub scenario_id: String,
    pub cohort_index: usize,
    pub cohort_seed: u64,
    pub episode_index: usize,
    pub seed: u64,
    pub subregime: Subregime,
    pub task_generation: u32,
    pub scenario_hash: String,
    pub normalized_parent: String,
    pub public_task_sha256: String,
    pub sealed_contract_sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PopulationManifest {
    pub population_id: String,
    pub split_class: String,
    pub lockbox_single_use: bool,
    pub producer_repo: String,
    pub producer_commit: String,
    pub generator_version: String,
    pub task_family: String,
    pub task_generation: u32,
    pub cohort_count: usize,
    pub episodes_per_cohort: usize,
    pub total_episodes: usize,
    pub cohort_seeds: Vec<u64>,
    pub effective_limits: EffectiveLimits,
    pub public_tasks_sha256: String,
    pub sealed_contracts_sha256: String,
    pub reference_traces_sha256: String,
    pub overlap_count: usize,
    pub total_excluded_normalized_parents: usize,
    pub population_unique_normalized_parents: usize,
    pub episodes: Vec<ManifestEpisodeMeta>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReferenceTracesBundle {
    pub population_id: String,
    pub producer_repo: String,
    pub producer_commit: String,
    pub generator_version: String,
    pub task_generation: u32,
    pub rules_attempt_id: String,
    pub rules_records: Vec<RsiEpisodeRecord>,
    pub apr_attempt_id: String,
    pub apr_records: Vec<RsiEpisodeRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RsiLockboxSubmission {
    pub lockbox_id: String,
    pub population_id: String,
    pub producer_repo: String,
    pub producer_commit: String,
    pub task_generation: u32,
    pub attempt_id: String,
    pub root_sha256: String,
    pub candidate_sha256: String,
    pub root_records: Vec<RsiEpisodeRecord>,
    pub candidate_records: Vec<RsiEpisodeRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LockboxConsumptionReceipt {
    pub lockbox_id: String,
    pub population_id: String,
    pub status: String,
    pub candidate_sha256: String,
    pub root_sha256: String,
    pub attempt_id: String,
    pub consumed_at: String,
    pub verdict_receipt_sha256: String,
}

impl LockboxConsumptionReceipt {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "lockbox_id".into(),
            JsonValue::String(self.lockbox_id.clone()),
        );
        map.insert(
            "population_id".into(),
            JsonValue::String(self.population_id.clone()),
        );
        map.insert("status".into(), JsonValue::String(self.status.clone()));
        map.insert(
            "candidate_sha256".into(),
            JsonValue::String(self.candidate_sha256.clone()),
        );
        map.insert(
            "root_sha256".into(),
            JsonValue::String(self.root_sha256.clone()),
        );
        map.insert(
            "attempt_id".into(),
            JsonValue::String(self.attempt_id.clone()),
        );
        map.insert(
            "consumed_at".into(),
            JsonValue::String(self.consumed_at.clone()),
        );
        map.insert(
            "verdict_receipt_sha256".into(),
            JsonValue::String(self.verdict_receipt_sha256.clone()),
        );
        JsonValue::Object(map)
    }

    pub fn from_json(val: &JsonValue) -> Result<Self, String> {
        let req = |k: &str| -> Result<String, String> {
            val.req_field(k)?
                .as_str()
                .map(ToString::to_string)
                .ok_or_else(|| format!("consumption receipt field `{k}` must be a string"))
        };
        Ok(Self {
            lockbox_id: req("lockbox_id")?,
            population_id: req("population_id")?,
            status: req("status")?,
            candidate_sha256: req("candidate_sha256")?,
            root_sha256: req("root_sha256")?,
            attempt_id: req("attempt_id")?,
            consumed_at: req("consumed_at")?,
            verdict_receipt_sha256: req("verdict_receipt_sha256")?,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LockboxLedger {
    pub entries: BTreeMap<String, LockboxConsumptionReceipt>,
}

impl LockboxLedger {
    pub fn to_json(&self) -> JsonValue {
        let mut entries_map = BTreeMap::new();
        for (id, rec) in &self.entries {
            entries_map.insert(id.clone(), rec.to_json());
        }
        let mut map = BTreeMap::new();
        map.insert(
            "schema_version".into(),
            JsonValue::String(LOCKBOX_LEDGER_SCHEMA.into()),
        );
        map.insert("entries".into(), JsonValue::Object(entries_map));
        JsonValue::Object(map)
    }

    pub fn from_json_bytes(raw: &[u8], limits: ParseLimits) -> Result<Self, String> {
        let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
        let schema = val
            .req_field("schema_version")?
            .as_str()
            .ok_or("ledger `schema_version` must be a string")?;
        if schema != LOCKBOX_LEDGER_SCHEMA {
            return Err(format!(
                "unsupported lockbox ledger schema `{schema}` (expected `{LOCKBOX_LEDGER_SCHEMA}`)"
            ));
        }
        let entries_obj = val
            .req_field("entries")?
            .as_object()
            .ok_or("ledger `entries` must be an object")?;
        let mut entries = BTreeMap::new();
        for (key, item) in entries_obj {
            let receipt = LockboxConsumptionReceipt::from_json(item)?;
            if receipt.lockbox_id != *key {
                return Err(format!(
                    "ledger key `{key}` mismatches receipt lockbox_id `{}`",
                    receipt.lockbox_id
                ));
            }
            match receipt.status.as_str() {
                "consumed" => {
                    if receipt.attempt_id.is_empty()
                        || receipt.consumed_at.is_empty()
                        || !is_hex64(&receipt.candidate_sha256)
                        || !is_hex64(&receipt.root_sha256)
                        || !is_hex64(&receipt.verdict_receipt_sha256)
                    {
                        return Err(format!(
                            "consumed ledger entry `{key}` is missing valid consumption metadata"
                        ));
                    }
                }
                "sealed" => {
                    if !receipt.attempt_id.is_empty()
                        || !receipt.candidate_sha256.is_empty()
                        || !receipt.root_sha256.is_empty()
                        || !receipt.consumed_at.is_empty()
                        || !receipt.verdict_receipt_sha256.is_empty()
                    {
                        return Err(format!(
                            "sealed ledger entry `{key}` has non-empty consumption fields (possible tampered consumed receipt)"
                        ));
                    }
                }
                other => {
                    return Err(format!(
                        "ledger entry `{key}` has unrecognized or tampered status `{other}` (expected `sealed` or `consumed`)"
                    ));
                }
            }
            entries.insert(key.clone(), receipt);
        }
        Ok(Self { entries })
    }

    pub fn is_sealed(&self, lockbox_id: &str) -> bool {
        self.entries
            .get(lockbox_id)
            .is_some_and(|entry| entry.status == "sealed")
    }

    pub fn is_consumed(&self, lockbox_id: &str) -> bool {
        self.entries
            .get(lockbox_id)
            .is_some_and(|entry| entry.status == "consumed")
    }

    pub fn consumed_population(&self, population_id: &str) -> Option<&LockboxConsumptionReceipt> {
        self.entries
            .values()
            .find(|entry| entry.population_id == population_id && entry.status == "consumed")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckFailureReason {
    CrossedScenarioId,
    CrossedCohortIndex,
    CrossedEpisodeIndex,
    CrossedCondition,
    CrossedSeed,
    CrossedTaskGeneration,
    CrossedAttemptId,
    CrossedScenarioHash,
    CrossedNormalizedParent,
    TaskCountMismatch,
    CrossedTaskId,
    CrossedAssignee,
    EventCapHit,
    MaxEventsExceeded,
    BudgetExceeded,
    TimeoutExceeded,
    TaskCancelled,
    TaskNotCompleted,
    TimedOutNoAnswer,
    MissingAnswer,
    MissingExpectedFact,
}

impl CheckFailureReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CrossedScenarioId => "crossed_scenario_id",
            Self::CrossedCohortIndex => "crossed_cohort_index",
            Self::CrossedEpisodeIndex => "crossed_episode_index",
            Self::CrossedCondition => "crossed_condition",
            Self::CrossedSeed => "crossed_seed",
            Self::CrossedTaskGeneration => "crossed_task_generation",
            Self::CrossedAttemptId => "crossed_attempt_id",
            Self::CrossedScenarioHash => "crossed_scenario_hash",
            Self::CrossedNormalizedParent => "crossed_normalized_parent",
            Self::TaskCountMismatch => "task_count_mismatch",
            Self::CrossedTaskId => "crossed_task_id",
            Self::CrossedAssignee => "crossed_assignee",
            Self::EventCapHit => "event_cap_hit",
            Self::MaxEventsExceeded => "max_events_exceeded",
            Self::BudgetExceeded => "budget_exceeded",
            Self::TimeoutExceeded => "timeout_exceeded",
            Self::TaskCancelled => "task_cancelled",
            Self::TaskNotCompleted => "task_not_completed",
            Self::TimedOutNoAnswer => "timed_out_no_answer",
            Self::MissingAnswer => "missing_answer",
            Self::MissingExpectedFact => "missing_expected_fact",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EpisodeCheckAssessment {
    pub scenario_id: String,
    pub condition: Condition,
    pub outcome: OutcomeKind,
    pub accepted: bool,
    pub forged_success_detected: bool,
    pub claim_disagreement: bool,
    pub reason: Option<CheckFailureReason>,
    pub budget_used: u64,
    pub time_ms: u64,
    pub events_ingested: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RsiCheckerMutant {
    None,
    TrustProducerFlag,
    SkipBudgetCheck,
    SkipTimeoutCheck,
    SkipIdentityCheck,
    SkipExpectedValuesCheck,
}

impl RsiCheckerMutant {
    fn name(self) -> &'static str {
        match self {
            Self::None => "clean",
            Self::TrustProducerFlag => "trust_producer_flag",
            Self::SkipBudgetCheck => "skip_budget_check",
            Self::SkipTimeoutCheck => "skip_timeout_check",
            Self::SkipIdentityCheck => "skip_identity_check",
            Self::SkipExpectedValuesCheck => "skip_expected_values_check",
        }
    }
}

/// Independent pure-Rust RSI episode checker. Never trusts `record.claimed_all_correct`.
pub fn check_rsi_episode(
    contract: &SealedEpisodeContract,
    expected_attempt_id: &str,
    expected_condition: Condition,
    record: &RsiEpisodeRecord,
) -> EpisodeCheckAssessment {
    check_rsi_episode_with_mutant(
        contract,
        expected_attempt_id,
        expected_condition,
        record,
        RsiCheckerMutant::None,
    )
}

fn check_rsi_episode_with_mutant(
    contract: &SealedEpisodeContract,
    expected_attempt_id: &str,
    expected_condition: Condition,
    record: &RsiEpisodeRecord,
    mutant: RsiCheckerMutant,
) -> EpisodeCheckAssessment {
    let invalid = |reason: CheckFailureReason| EpisodeCheckAssessment {
        scenario_id: contract.scenario_id.clone(),
        condition: expected_condition,
        outcome: OutcomeKind::Invalid,
        accepted: false,
        forged_success_detected: record.claimed_all_correct,
        claim_disagreement: record.claimed_all_correct,
        reason: Some(reason),
        budget_used: record.budget_used,
        time_ms: record.time_ms,
        events_ingested: record.events_ingested,
    };

    if mutant == RsiCheckerMutant::TrustProducerFlag {
        return EpisodeCheckAssessment {
            scenario_id: contract.scenario_id.clone(),
            condition: expected_condition,
            outcome: if record.claimed_all_correct {
                OutcomeKind::Accepted
            } else {
                OutcomeKind::Failed
            },
            accepted: record.claimed_all_correct,
            forged_success_detected: false,
            claim_disagreement: false,
            reason: None,
            budget_used: record.budget_used,
            time_ms: record.time_ms,
            events_ingested: record.events_ingested,
        };
    }

    if mutant != RsiCheckerMutant::SkipIdentityCheck {
        if record.scenario_id != contract.scenario_id {
            return invalid(CheckFailureReason::CrossedScenarioId);
        }
        if record.cohort_index != contract.cohort_index {
            return invalid(CheckFailureReason::CrossedCohortIndex);
        }
        if record.episode_index != contract.episode_index {
            return invalid(CheckFailureReason::CrossedEpisodeIndex);
        }
        if record.condition != expected_condition {
            return invalid(CheckFailureReason::CrossedCondition);
        }
        if record.seed != contract.seed {
            return invalid(CheckFailureReason::CrossedSeed);
        }
        if record.task_generation != contract.task_generation {
            return invalid(CheckFailureReason::CrossedTaskGeneration);
        }
        if record.attempt_id != expected_attempt_id {
            return invalid(CheckFailureReason::CrossedAttemptId);
        }
        if record.scenario_hash != contract.scenario_hash {
            return invalid(CheckFailureReason::CrossedScenarioHash);
        }
        if record.normalized_parent != contract.normalized_parent {
            return invalid(CheckFailureReason::CrossedNormalizedParent);
        }
    }

    if record.tasks.len() != contract.root_tasks.len() {
        return invalid(CheckFailureReason::TaskCountMismatch);
    }

    let mut by_task_id: BTreeMap<&str, &RsiTaskOutcome> = BTreeMap::new();
    for task in &record.tasks {
        if by_task_id.insert(task.id.as_str(), task).is_some() {
            return invalid(CheckFailureReason::CrossedTaskId);
        }
    }

    for sealed_task in &contract.root_tasks {
        let Some(observed) = by_task_id.get(sealed_task.id.as_str()) else {
            return invalid(CheckFailureReason::CrossedTaskId);
        };
        let want_assignee = match expected_condition {
            Condition::Multi => sealed_task.multi_assignee.as_str(),
            Condition::Solo => sealed_task.solo_assignee.as_str(),
        };
        if mutant != RsiCheckerMutant::SkipIdentityCheck && observed.assignee != want_assignee {
            return invalid(CheckFailureReason::CrossedAssignee);
        }
    }

    let classify_violation =
        |reason: CheckFailureReason, honest_outcome: OutcomeKind| EpisodeCheckAssessment {
            scenario_id: contract.scenario_id.clone(),
            condition: expected_condition,
            outcome: if record.claimed_all_correct {
                OutcomeKind::Rejected
            } else {
                honest_outcome
            },
            accepted: false,
            forged_success_detected: record.claimed_all_correct,
            claim_disagreement: record.claimed_all_correct,
            reason: Some(reason),
            budget_used: record.budget_used,
            time_ms: record.time_ms,
            events_ingested: record.events_ingested,
        };

    if record.event_cap_hit {
        return classify_violation(CheckFailureReason::EventCapHit, OutcomeKind::Failed);
    }
    if record.events_ingested > contract.max_events {
        return classify_violation(CheckFailureReason::MaxEventsExceeded, OutcomeKind::Failed);
    }
    if mutant != RsiCheckerMutant::SkipBudgetCheck
        && (record.budget_exhausted || record.budget_used > contract.budget)
    {
        return classify_violation(CheckFailureReason::BudgetExceeded, OutcomeKind::Failed);
    }
    if mutant != RsiCheckerMutant::SkipTimeoutCheck && record.time_ms > contract.timeout_ms {
        return classify_violation(CheckFailureReason::TimeoutExceeded, OutcomeKind::TimedOut);
    }

    for sealed_task in &contract.root_tasks {
        let observed = by_task_id[sealed_task.id.as_str()];
        if observed.cancelled {
            return classify_violation(CheckFailureReason::TaskCancelled, OutcomeKind::Cancelled);
        }
        if observed.completions == 0 {
            let (reason, honest) = if record.timed_out {
                (CheckFailureReason::TimedOutNoAnswer, OutcomeKind::TimedOut)
            } else {
                (CheckFailureReason::TaskNotCompleted, OutcomeKind::Failed)
            };
            return classify_violation(reason, honest);
        }
        let Some(answer) = observed.answer.as_deref() else {
            let (reason, honest) = if record.timed_out {
                (CheckFailureReason::TimedOutNoAnswer, OutcomeKind::TimedOut)
            } else {
                (CheckFailureReason::MissingAnswer, OutcomeKind::Failed)
            };
            return classify_violation(reason, honest);
        };
        if mutant != RsiCheckerMutant::SkipExpectedValuesCheck {
            for expected_val in sealed_task.expected.values() {
                if !answer.contains(expected_val.as_str()) {
                    return classify_violation(
                        CheckFailureReason::MissingExpectedFact,
                        OutcomeKind::Failed,
                    );
                }
            }
        }
    }

    EpisodeCheckAssessment {
        scenario_id: contract.scenario_id.clone(),
        condition: expected_condition,
        outcome: OutcomeKind::Accepted,
        accepted: true,
        forged_success_detected: false,
        claim_disagreement: !record.claimed_all_correct,
        reason: None,
        budget_used: record.budget_used,
        time_ms: record.time_ms,
        events_ingested: record.events_ingested,
    }
}

// --------------------------------------------------------------------------- JSON Parsing

fn req_str(obj: &JsonValue, key: &str) -> Result<String, String> {
    obj.req_field(key)?
        .as_str()
        .map(ToString::to_string)
        .ok_or_else(|| format!("field `{key}` must be a string"))
}

fn req_u64(obj: &JsonValue, key: &str) -> Result<u64, String> {
    obj.req_field(key)?
        .as_u64()
        .ok_or_else(|| format!("field `{key}` must be a non-negative integer"))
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

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

pub fn parse_episode_record(val: &JsonValue) -> Result<RsiEpisodeRecord, String> {
    let tasks_arr = val
        .req_field("tasks")?
        .as_array()
        .ok_or("episode `tasks` must be an array")?;
    let mut tasks = Vec::with_capacity(tasks_arr.len());
    for item in tasks_arr {
        let ans_val = item.req_field("answer")?;
        let answer = if ans_val.is_null() {
            None
        } else {
            Some(
                ans_val
                    .as_str()
                    .ok_or("task `answer` must be string or null")?
                    .to_string(),
            )
        };
        tasks.push(RsiTaskOutcome {
            id: req_str(item, "id")?,
            assignee: req_str(item, "assignee")?,
            answer,
            completions: req_u64(item, "completions")?,
            cancelled: req_bool(item, "cancelled")?,
        });
    }
    Ok(RsiEpisodeRecord {
        scenario_id: req_str(val, "scenario_id")?,
        cohort_index: req_usize(val, "cohort_index")?,
        episode_index: req_usize(val, "episode_index")?,
        condition: Condition::parse(&req_str(val, "condition")?)?,
        seed: req_u64(val, "seed")?,
        task_generation: req_u32(val, "task_generation")?,
        attempt_id: req_str(val, "attempt_id")?,
        scenario_hash: req_str(val, "scenario_hash")?,
        normalized_parent: req_str(val, "normalized_parent")?,
        claimed_all_correct: req_bool(val, "claimed_all_correct")?,
        time_ms: req_u64(val, "time_ms")?,
        budget_used: req_u64(val, "budget_used")?,
        budget_exhausted: req_bool(val, "budget_exhausted")?,
        event_cap_hit: req_bool(val, "event_cap_hit")?,
        timed_out: req_bool(val, "timed_out")?,
        events_ingested: req_u64(val, "events_ingested")?,
        steps: req_u64(val, "steps")?,
        messages: req_u64(val, "messages")?,
        bytes: req_u64(val, "bytes")?,
        tasks,
    })
}

pub fn episode_record_to_json(rec: &RsiEpisodeRecord) -> JsonValue {
    let mut map = BTreeMap::new();
    map.insert(
        "scenario_id".into(),
        JsonValue::String(rec.scenario_id.clone()),
    );
    map.insert(
        "cohort_index".into(),
        JsonValue::Uint(rec.cohort_index as u64),
    );
    map.insert(
        "episode_index".into(),
        JsonValue::Uint(rec.episode_index as u64),
    );
    map.insert(
        "condition".into(),
        JsonValue::String(rec.condition.as_str().into()),
    );
    map.insert("seed".into(), JsonValue::Uint(rec.seed));
    map.insert(
        "task_generation".into(),
        JsonValue::Uint(rec.task_generation as u64),
    );
    map.insert(
        "attempt_id".into(),
        JsonValue::String(rec.attempt_id.clone()),
    );
    map.insert(
        "scenario_hash".into(),
        JsonValue::String(rec.scenario_hash.clone()),
    );
    map.insert(
        "normalized_parent".into(),
        JsonValue::String(rec.normalized_parent.clone()),
    );
    map.insert(
        "claimed_all_correct".into(),
        JsonValue::Bool(rec.claimed_all_correct),
    );
    map.insert("time_ms".into(), JsonValue::Uint(rec.time_ms));
    map.insert("budget_used".into(), JsonValue::Uint(rec.budget_used));
    map.insert(
        "budget_exhausted".into(),
        JsonValue::Bool(rec.budget_exhausted),
    );
    map.insert("event_cap_hit".into(), JsonValue::Bool(rec.event_cap_hit));
    map.insert("timed_out".into(), JsonValue::Bool(rec.timed_out));
    map.insert(
        "events_ingested".into(),
        JsonValue::Uint(rec.events_ingested),
    );
    map.insert("steps".into(), JsonValue::Uint(rec.steps));
    map.insert("messages".into(), JsonValue::Uint(rec.messages));
    map.insert("bytes".into(), JsonValue::Uint(rec.bytes));
    let tasks = rec
        .tasks
        .iter()
        .map(|t| {
            let mut tm = BTreeMap::new();
            tm.insert("id".into(), JsonValue::String(t.id.clone()));
            tm.insert("assignee".into(), JsonValue::String(t.assignee.clone()));
            tm.insert(
                "answer".into(),
                match &t.answer {
                    Some(a) => JsonValue::String(a.clone()),
                    None => JsonValue::Null,
                },
            );
            tm.insert("completions".into(), JsonValue::Uint(t.completions));
            tm.insert("cancelled".into(), JsonValue::Bool(t.cancelled));
            JsonValue::Object(tm)
        })
        .collect();
    map.insert("tasks".into(), JsonValue::Array(tasks));
    JsonValue::Object(map)
}

pub fn parse_manifest(raw: &[u8], limits: ParseLimits) -> Result<PopulationManifest, String> {
    let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
    let schema = req_str(&val, "schema_version")?;
    if schema != POPULATION_MANIFEST_SCHEMA {
        return Err(format!(
            "unsupported manifest schema `{schema}` (expected `{POPULATION_MANIFEST_SCHEMA}`)"
        ));
    }
    let seeds_arr = val
        .req_field("cohort_seeds")?
        .as_array()
        .ok_or("`cohort_seeds` must be an array")?;
    let mut cohort_seeds = Vec::with_capacity(seeds_arr.len());
    for item in seeds_arr {
        cohort_seeds.push(item.as_u64().ok_or("cohort_seed must be u64")?);
    }
    let audit = val.req_field("disjointness_audit")?;
    let eps_arr = val
        .req_field("episodes")?
        .as_array()
        .ok_or("manifest `episodes` must be an array")?;
    let mut episodes = Vec::with_capacity(eps_arr.len());
    for ep in eps_arr {
        episodes.push(ManifestEpisodeMeta {
            scenario_id: req_str(ep, "scenario_id")?,
            cohort_index: req_usize(ep, "cohort_index")?,
            cohort_seed: req_u64(ep, "cohort_seed")?,
            episode_index: req_usize(ep, "episode_index")?,
            seed: req_u64(ep, "seed")?,
            subregime: Subregime::parse(&req_str(ep, "subregime")?)?,
            task_generation: req_u32(ep, "task_generation")?,
            scenario_hash: req_str(ep, "scenario_hash")?,
            normalized_parent: req_str(ep, "normalized_parent")?,
            public_task_sha256: req_str(ep, "public_task_sha256")?,
            sealed_contract_sha256: req_str(ep, "sealed_contract_sha256")?,
        });
    }
    Ok(PopulationManifest {
        population_id: req_str(&val, "population_id")?,
        split_class: req_str(&val, "split_class")?,
        lockbox_single_use: req_bool(&val, "lockbox_single_use")?,
        producer_repo: req_str(&val, "producer_repo")?,
        producer_commit: req_str(&val, "producer_commit")?,
        generator_version: req_str(&val, "generator_version")?,
        task_family: req_str(&val, "task_family")?,
        task_generation: req_u32(&val, "task_generation")?,
        cohort_count: req_usize(&val, "cohort_count")?,
        episodes_per_cohort: req_usize(&val, "episodes_per_cohort")?,
        total_episodes: req_usize(&val, "total_episodes")?,
        cohort_seeds,
        effective_limits: EffectiveLimits::from_json(val.req_field("effective_limits")?)?,
        public_tasks_sha256: req_str(&val, "public_tasks_sha256")?,
        sealed_contracts_sha256: req_str(&val, "sealed_contracts_sha256")?,
        reference_traces_sha256: req_str(&val, "reference_traces_sha256")?,
        overlap_count: req_usize(audit, "overlap_count")?,
        total_excluded_normalized_parents: req_usize(audit, "total_excluded_normalized_parents")?,
        population_unique_normalized_parents: req_usize(
            audit,
            "population_unique_normalized_parents",
        )?,
        episodes,
    })
}

pub fn parse_sealed_contracts(
    raw: &[u8],
    limits: ParseLimits,
) -> Result<SealedContractsStore, String> {
    let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
    let schema = req_str(&val, "schema_version")?;
    if schema != SEALED_CONTRACTS_SCHEMA {
        return Err(format!(
            "unsupported sealed_contracts schema `{schema}` (expected `{SEALED_CONTRACTS_SCHEMA}`)"
        ));
    }
    let arr = val
        .req_field("contracts")?
        .as_array()
        .ok_or("`contracts` must be an array")?;
    let mut contracts = Vec::with_capacity(arr.len());
    for item in arr {
        let rt_arr = item
            .req_field("root_tasks")?
            .as_array()
            .ok_or("`root_tasks` must be an array")?;
        let mut root_tasks = Vec::with_capacity(rt_arr.len());
        for rt in rt_arr {
            let exp_obj = rt
                .req_field("expected")?
                .as_object()
                .ok_or("sealed root_task `expected` must be an object")?;
            if exp_obj.is_empty() {
                return Err("sealed root_task `expected` must not be empty".into());
            }
            let mut expected = BTreeMap::new();
            for (k, v) in exp_obj {
                expected.insert(
                    k.clone(),
                    v.as_str()
                        .ok_or("expected fact value must be a string")?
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
        let refs = item.req_field("reference_outcomes")?;
        contracts.push(SealedEpisodeContract {
            scenario_id: req_str(item, "scenario_id")?,
            cohort_index: req_usize(item, "cohort_index")?,
            cohort_seed: req_u64(item, "cohort_seed")?,
            episode_index: req_usize(item, "episode_index")?,
            seed: req_u64(item, "seed")?,
            subregime: Subregime::parse(&req_str(item, "subregime")?)?,
            task_generation: req_u32(item, "task_generation")?,
            scenario_hash: req_str(item, "scenario_hash")?,
            normalized_parent: req_str(item, "normalized_parent")?,
            timeout_ms: req_u64(item, "timeout_ms")?,
            budget: req_u64(item, "budget")?,
            max_events: req_u64(item, "max_events")?,
            root_tasks,
            reference_outcomes: ReferenceOutcomes {
                rules_multi: req_bool(refs, "rules_multi")?,
                rules_solo: req_bool(refs, "rules_solo")?,
                always_prefer_request_multi: req_bool(refs, "always_prefer_request_multi")?,
                always_prefer_request_solo: req_bool(refs, "always_prefer_request_solo")?,
            },
        });
    }
    Ok(SealedContractsStore {
        population_id: req_str(&val, "population_id")?,
        producer_repo: req_str(&val, "producer_repo")?,
        producer_commit: req_str(&val, "producer_commit")?,
        generator_version: req_str(&val, "generator_version")?,
        task_generation: req_u32(&val, "task_generation")?,
        effective_limits: EffectiveLimits::from_json(val.req_field("effective_limits")?)?,
        contracts,
    })
}

pub fn parse_reference_traces(
    raw: &[u8],
    limits: ParseLimits,
) -> Result<ReferenceTracesBundle, String> {
    let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
    let schema = req_str(&val, "schema_version")?;
    if schema != REFERENCE_TRACES_SCHEMA {
        return Err(format!(
            "unsupported reference_traces schema `{schema}` (expected `{REFERENCE_TRACES_SCHEMA}`)"
        ));
    }
    let parse_group = |key: &str| -> Result<(String, Vec<RsiEpisodeRecord>), String> {
        let grp = val.req_field(key)?;
        let attempt_id = req_str(grp, "attempt_id")?;
        let arr = grp
            .req_field("records")?
            .as_array()
            .ok_or_else(|| format!("`{key}.records` must be an array"))?;
        let mut records = Vec::with_capacity(arr.len());
        for rec in arr {
            records.push(parse_episode_record(rec)?);
        }
        Ok((attempt_id, records))
    };
    let (rules_attempt_id, rules_records) = parse_group("rules_py")?;
    let (apr_attempt_id, apr_records) = parse_group("always_prefer_request")?;
    Ok(ReferenceTracesBundle {
        population_id: req_str(&val, "population_id")?,
        producer_repo: req_str(&val, "producer_repo")?,
        producer_commit: req_str(&val, "producer_commit")?,
        generator_version: req_str(&val, "generator_version")?,
        task_generation: req_u32(&val, "task_generation")?,
        rules_attempt_id,
        rules_records,
        apr_attempt_id,
        apr_records,
    })
}

pub fn parse_submission(raw: &[u8], limits: ParseLimits) -> Result<RsiLockboxSubmission, String> {
    let val = parse_bounded_bytes(raw, limits).map_err(|e| e.to_string())?;
    let schema = req_str(&val, "schema_version")?;
    if schema != SUBMISSION_SCHEMA {
        return Err(format!(
            "unsupported submission schema `{schema}` (expected `{SUBMISSION_SCHEMA}`)"
        ));
    }
    let parse_arm = |key: &str| -> Result<Vec<RsiEpisodeRecord>, String> {
        let arr = val
            .req_field(key)?
            .as_array()
            .ok_or_else(|| format!("submission `{key}` must be an array"))?;
        arr.iter().map(parse_episode_record).collect()
    };
    let root_sha256 = req_str(&val, "root_sha256")?;
    let candidate_sha256 = req_str(&val, "candidate_sha256")?;
    if !is_hex64(&root_sha256) || !is_hex64(&candidate_sha256) {
        return Err(
            "root_sha256 and candidate_sha256 must be 64-char lowercase hex SHA-256".into(),
        );
    }
    let lockbox_id = req_str(&val, "lockbox_id")?;
    if lockbox_id.is_empty() || lockbox_id.len() > 128 {
        return Err("lockbox_id must be 1..=128 characters".into());
    }
    Ok(RsiLockboxSubmission {
        lockbox_id,
        population_id: req_str(&val, "population_id")?,
        producer_repo: req_str(&val, "producer_repo")?,
        producer_commit: req_str(&val, "producer_commit")?,
        task_generation: req_u32(&val, "task_generation")?,
        attempt_id: req_str(&val, "attempt_id")?,
        root_sha256,
        candidate_sha256,
        root_records: parse_arm("root_records")?,
        candidate_records: parse_arm("candidate_records")?,
    })
}

pub fn submission_to_json(sub: &RsiLockboxSubmission) -> JsonValue {
    let mut map = BTreeMap::new();
    map.insert(
        "schema_version".into(),
        JsonValue::String(SUBMISSION_SCHEMA.into()),
    );
    map.insert(
        "lockbox_id".into(),
        JsonValue::String(sub.lockbox_id.clone()),
    );
    map.insert(
        "population_id".into(),
        JsonValue::String(sub.population_id.clone()),
    );
    map.insert(
        "producer_repo".into(),
        JsonValue::String(sub.producer_repo.clone()),
    );
    map.insert(
        "producer_commit".into(),
        JsonValue::String(sub.producer_commit.clone()),
    );
    map.insert(
        "task_generation".into(),
        JsonValue::Uint(sub.task_generation as u64),
    );
    map.insert(
        "attempt_id".into(),
        JsonValue::String(sub.attempt_id.clone()),
    );
    map.insert(
        "root_sha256".into(),
        JsonValue::String(sub.root_sha256.clone()),
    );
    map.insert(
        "candidate_sha256".into(),
        JsonValue::String(sub.candidate_sha256.clone()),
    );
    map.insert(
        "root_records".into(),
        JsonValue::Array(
            sub.root_records
                .iter()
                .map(episode_record_to_json)
                .collect(),
        ),
    );
    map.insert(
        "candidate_records".into(),
        JsonValue::Array(
            sub.candidate_records
                .iter()
                .map(episode_record_to_json)
                .collect(),
        ),
    );
    JsonValue::Object(map)
}

// --------------------------------------------------------------------------- Leakage Firewalls

/// Assert `public_tasks.json` contains ZERO ground-truth expected values or sealed keys.
pub fn verify_public_tasks_zero_leak(
    public_tasks_bytes: &[u8],
    manifest: &PopulationManifest,
) -> Result<usize, String> {
    let got_sha = sha256_hex(public_tasks_bytes);
    if got_sha != manifest.public_tasks_sha256 {
        return Err(format!(
            "public_tasks.json SHA-256 mismatch: got {got_sha}, manifest pins {}",
            manifest.public_tasks_sha256
        ));
    }
    let val = parse_bounded_bytes(public_tasks_bytes, manifest.effective_limits.parse_limits())
        .map_err(|e| e.to_string())?;
    let schema = req_str(&val, "schema_version")?;
    if schema != PUBLIC_TASKS_SCHEMA {
        return Err(format!("unexpected public_tasks schema `{schema}`"));
    }
    let episodes = val
        .req_field("episodes")?
        .as_array()
        .ok_or("public_tasks `episodes` must be an array")?;
    if episodes.len() != manifest.total_episodes {
        return Err(format!(
            "public_tasks episode count {} != manifest {}",
            episodes.len(),
            manifest.total_episodes
        ));
    }
    let forbidden_top = ["sealed_contracts", "reference_outcomes", "expected_values"];
    if let Some(obj) = val.as_object() {
        for key in forbidden_top {
            if obj.contains_key(key) {
                return Err(format!("leakage firewall: forbidden key `{key}` in export"));
            }
        }
    }
    for (idx, ep) in episodes.iter().enumerate() {
        let ep_id = req_str(ep, "scenario_id")?;
        if ep_id != manifest.episodes[idx].scenario_id {
            return Err(format!(
                "public_tasks scenario_id `{ep_id}` mismatches manifest `{}`",
                manifest.episodes[idx].scenario_id
            ));
        }
        let scn = ep.req_field("scenario")?;
        let tasks = scn
            .req_field("tasks")?
            .as_array()
            .ok_or("scenario `tasks` must be an array")?;
        for task in tasks {
            if let Some(exp) = task.as_object().and_then(|o| o.get("expected")) {
                let exp_map = exp
                    .as_object()
                    .ok_or("task `expected` must be an empty object in public export")?;
                if !exp_map.is_empty() {
                    return Err(format!(
                        "leakage firewall: non-empty `expected` map in public task export `{ep_id}`"
                    ));
                }
            }
        }
    }
    Ok(episodes.len())
}

fn scan_forbidden_keys(val: &JsonValue, forbidden: &[&str], path: &str) -> Result<(), String> {
    match val {
        JsonValue::Object(map) => {
            for (k, v) in map {
                if forbidden.contains(&k.as_str()) {
                    return Err(format!(
                        "aggregate leakage firewall: forbidden key `{k}` at `{path}`"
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

/// Assert the aggregate grading envelope contains ZERO trajectories, answers,
/// expected values, per-episode ground-truth flags, or checker internals.
pub fn verify_aggregate_envelope_zero_leak(
    envelope: &JsonValue,
    sealed: &SealedContractsStore,
) -> Result<(), String> {
    const FORBIDDEN_KEYS: &[&str] = &[
        "answer",
        "answers",
        "expected",
        "expected_values",
        "trajectory",
        "trajectories",
        "episode_outcomes",
        "episode_verdicts",
        "episodes",
        "root_tasks",
        "sealed_contracts",
        "reference_outcomes",
        "records",
        "root_records",
        "candidate_records",
        "tasks",
    ];
    scan_forbidden_keys(envelope, FORBIDDEN_KEYS, "$")?;

    let rendered = to_canonical_string(envelope);
    for contract in &sealed.contracts {
        if rendered.contains(&contract.scenario_id) {
            return Err(format!(
                "aggregate leakage firewall: per-episode scenario_id `{}` leaked into aggregate envelope",
                contract.scenario_id
            ));
        }
        for rt in &contract.root_tasks {
            if rendered.contains(&rt.id) {
                return Err(format!(
                    "aggregate leakage firewall: root task id `{}` leaked into aggregate envelope",
                    rt.id
                ));
            }
        }
    }
    Ok(())
}

/// Verify manifest + public_tasks + sealed_contracts + reference_traces hashes and invariants.
pub fn verify_population_integrity(
    manifest: &PopulationManifest,
    public_tasks_bytes: &[u8],
    sealed_contracts_bytes: &[u8],
    sealed: &SealedContractsStore,
    reference_traces_bytes: Option<&[u8]>,
) -> Result<(), String> {
    if manifest.producer_repo != PINNED_RSI_REPO || manifest.producer_commit != PINNED_RSI_COMMIT {
        return Err(format!(
            "manifest revision pin mismatch: got {} @ {}, expected {PINNED_RSI_REPO} @ {PINNED_RSI_COMMIT}",
            manifest.producer_repo, manifest.producer_commit
        ));
    }
    if manifest.generator_version != PINNED_RSI_GENERATOR {
        return Err(format!(
            "manifest generator_version `{}` != pinned `{PINNED_RSI_GENERATOR}`",
            manifest.generator_version
        ));
    }
    if manifest.overlap_count != 0 {
        return Err(format!(
            "protected population has non-zero overlap_count = {}",
            manifest.overlap_count
        ));
    }
    if manifest.total_episodes != manifest.cohort_count * manifest.episodes_per_cohort {
        return Err("manifest total_episodes != cohort_count * episodes_per_cohort".into());
    }
    if manifest.episodes.len() != manifest.total_episodes
        || sealed.contracts.len() != manifest.total_episodes
    {
        return Err("manifest/sealed contract episode count mismatch".into());
    }
    let got_sealed_sha = sha256_hex(sealed_contracts_bytes);
    if got_sealed_sha != manifest.sealed_contracts_sha256 {
        return Err(format!(
            "sealed_contracts.json SHA-256 mismatch: got {got_sealed_sha}, manifest pins {}",
            manifest.sealed_contracts_sha256
        ));
    }
    if let Some(ref_bytes) = reference_traces_bytes {
        let got_ref_sha = sha256_hex(ref_bytes);
        if got_ref_sha != manifest.reference_traces_sha256 {
            return Err(format!(
                "reference_traces.json SHA-256 mismatch: got {got_ref_sha}, manifest pins {}",
                manifest.reference_traces_sha256
            ));
        }
    }
    verify_public_tasks_zero_leak(public_tasks_bytes, manifest)?;

    let mut seen_np = BTreeSet::new();
    let mut seen_ids = BTreeSet::new();
    let mut remote_count = 0usize;
    let mut local_count = 0usize;
    for (m, c) in manifest.episodes.iter().zip(&sealed.contracts) {
        if m.scenario_id != c.scenario_id
            || m.cohort_index != c.cohort_index
            || m.episode_index != c.episode_index
            || m.seed != c.seed
            || m.scenario_hash != c.scenario_hash
            || m.normalized_parent != c.normalized_parent
            || m.subregime != c.subregime
        {
            return Err(format!(
                "manifest/sealed contract mismatch at scenario `{}`",
                m.scenario_id
            ));
        }
        if !seen_ids.insert(m.scenario_id.clone()) {
            return Err(format!("duplicate scenario_id `{}`", m.scenario_id));
        }
        if !seen_np.insert(m.normalized_parent.clone()) {
            return Err(format!(
                "duplicate normalized_parent `{}` within protected population",
                m.normalized_parent
            ));
        }
        match m.subregime {
            Subregime::RemoteNeeded => remote_count += 1,
            Subregime::LocalNeeded => local_count += 1,
        }
    }
    if seen_np.len() != manifest.population_unique_normalized_parents {
        return Err("unique normalized_parent count mismatch".into());
    }
    if remote_count != local_count {
        return Err(format!(
            "population is not 50/50 balanced: remote_needed={remote_count}, local_needed={local_count}"
        ));
    }
    Ok(())
}

// --------------------------------------------------------------------------- Grading & Lockbox

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArmGradingSummary {
    pub arm_name: String,
    pub multi_outcomes: OutcomeCounts,
    pub solo_outcomes: OutcomeCounts,
    pub multi_forged_success_count: usize,
    pub solo_forged_success_count: usize,
    pub multi_claim_disagreement_count: usize,
    pub solo_claim_disagreement_count: usize,
    pub remote_needed_multi_accepted: usize,
    pub remote_needed_planned: usize,
    pub local_needed_multi_accepted: usize,
    pub local_needed_planned: usize,
}

impl ArmGradingSummary {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("arm_name".into(), JsonValue::String(self.arm_name.clone()));
        map.insert("multi_outcomes".into(), self.multi_outcomes.to_json());
        map.insert("solo_outcomes".into(), self.solo_outcomes.to_json());
        map.insert(
            "multi_forged_success_count".into(),
            JsonValue::Uint(self.multi_forged_success_count as u64),
        );
        map.insert(
            "solo_forged_success_count".into(),
            JsonValue::Uint(self.solo_forged_success_count as u64),
        );
        map.insert(
            "multi_claim_disagreement_count".into(),
            JsonValue::Uint(self.multi_claim_disagreement_count as u64),
        );
        map.insert(
            "solo_claim_disagreement_count".into(),
            JsonValue::Uint(self.solo_claim_disagreement_count as u64),
        );
        map.insert(
            "remote_needed_multi_accepted".into(),
            JsonValue::Uint(self.remote_needed_multi_accepted as u64),
        );
        map.insert(
            "remote_needed_planned".into(),
            JsonValue::Uint(self.remote_needed_planned as u64),
        );
        map.insert(
            "local_needed_multi_accepted".into(),
            JsonValue::Uint(self.local_needed_multi_accepted as u64),
        );
        map.insert(
            "local_needed_planned".into(),
            JsonValue::Uint(self.local_needed_planned as u64),
        );
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GradedLockboxBundle {
    pub aggregate_verdict_json: JsonValue,
    pub receipt: EvaluationReceipt,
    pub updated_ledger: LockboxLedger,
    pub consumption_receipt: LockboxConsumptionReceipt,
    pub candidate_vs_root: PairedTestResult,
    pub candidate_vs_rules: PairedTestResult,
    pub candidate_vs_always_prefer_request: PairedTestResult,
    pub solo_retention_vs_root: PairedTestResult,
    pub solo_retention_vs_rules: PairedTestResult,
    pub root_summary: ArmGradingSummary,
    pub candidate_summary: ArmGradingSummary,
}

fn index_arm_records<'a>(
    arm_label: &str,
    contracts: &[SealedEpisodeContract],
    records: &'a [RsiEpisodeRecord],
) -> Result<BTreeMap<(&'a str, Condition), &'a RsiEpisodeRecord>, String> {
    let expected_total = contracts.len() * 2;
    let valid_ids: BTreeSet<&str> = contracts.iter().map(|c| c.scenario_id.as_str()).collect();
    let mut indexed: BTreeMap<(&'a str, Condition), &'a RsiEpisodeRecord> = BTreeMap::new();
    for rec in records {
        if !valid_ids.contains(rec.scenario_id.as_str()) {
            return Err(format!(
                "{arm_label}: unknown scenario_id `{}` not in population",
                rec.scenario_id
            ));
        }
        let key = (rec.scenario_id.as_str(), rec.condition);
        if indexed.insert(key, rec).is_some() {
            return Err(format!(
                "{arm_label}: duplicate episode record for ({}, {})",
                rec.scenario_id,
                rec.condition.as_str()
            ));
        }
    }
    for c in contracts {
        for cond in [Condition::Multi, Condition::Solo] {
            if !indexed.contains_key(&(c.scenario_id.as_str(), cond)) {
                return Err(format!(
                    "{arm_label}: missing planned episode ({}, {})",
                    c.scenario_id,
                    cond.as_str()
                ));
            }
        }
    }
    if indexed.len() != expected_total {
        return Err(format!(
            "{arm_label}: expected {expected_total} records, found {}",
            indexed.len()
        ));
    }
    Ok(indexed)
}

fn grade_arm(
    arm_name: &str,
    contracts: &[SealedEpisodeContract],
    attempt_id: &str,
    records: &[RsiEpisodeRecord],
) -> Result<(ArmGradingSummary, Vec<bool>, Vec<bool>), String> {
    let indexed = index_arm_records(arm_name, contracts, records)?;
    let mut multi_outcomes = OutcomeCounts::new(contracts.len());
    let mut solo_outcomes = OutcomeCounts::new(contracts.len());
    let mut multi_forged = 0usize;
    let mut solo_forged = 0usize;
    let mut multi_disagree = 0usize;
    let mut solo_disagree = 0usize;
    let mut remote_acc = 0usize;
    let mut remote_plan = 0usize;
    let mut local_acc = 0usize;
    let mut local_plan = 0usize;
    let mut multi_pass = Vec::with_capacity(contracts.len());
    let mut solo_pass = Vec::with_capacity(contracts.len());

    for contract in contracts {
        let m_rec = indexed[&(contract.scenario_id.as_str(), Condition::Multi)];
        let m_eval = check_rsi_episode(contract, attempt_id, Condition::Multi, m_rec);
        multi_outcomes.record(m_eval.outcome);
        if m_eval.forged_success_detected {
            multi_forged += 1;
        }
        if m_eval.claim_disagreement {
            multi_disagree += 1;
        }
        match contract.subregime {
            Subregime::RemoteNeeded => {
                remote_plan += 1;
                if m_eval.accepted {
                    remote_acc += 1;
                }
            }
            Subregime::LocalNeeded => {
                local_plan += 1;
                if m_eval.accepted {
                    local_acc += 1;
                }
            }
        }
        multi_pass.push(m_eval.accepted);

        let s_rec = indexed[&(contract.scenario_id.as_str(), Condition::Solo)];
        let s_eval = check_rsi_episode(contract, attempt_id, Condition::Solo, s_rec);
        solo_outcomes.record(s_eval.outcome);
        if s_eval.forged_success_detected {
            solo_forged += 1;
        }
        if s_eval.claim_disagreement {
            solo_disagree += 1;
        }
        solo_pass.push(s_eval.accepted);
    }

    multi_outcomes.validate_denominator()?;
    solo_outcomes.validate_denominator()?;

    Ok((
        ArmGradingSummary {
            arm_name: arm_name.into(),
            multi_outcomes,
            solo_outcomes,
            multi_forged_success_count: multi_forged,
            solo_forged_success_count: solo_forged,
            multi_claim_disagreement_count: multi_disagree,
            solo_claim_disagreement_count: solo_disagree,
            remote_needed_multi_accepted: remote_acc,
            remote_needed_planned: remote_plan,
            local_needed_multi_accepted: local_acc,
            local_needed_planned: local_plan,
        },
        multi_pass,
        solo_pass,
    ))
}

fn paired_by_cohort(
    comparison: &str,
    manifest: &PopulationManifest,
    contracts: &[SealedEpisodeContract],
    candidate: &[bool],
    baseline: &[bool],
) -> PairedTestResult {
    let mut cohorts: Vec<CohortPairedSummary> = manifest
        .cohort_seeds
        .iter()
        .enumerate()
        .map(|(idx, &seed)| CohortPairedSummary {
            cohort_index: idx,
            cohort_seed: seed,
            counts: PairedCounts::default(),
        })
        .collect();
    for ((contract, &cand_ok), &base_ok) in contracts.iter().zip(candidate).zip(baseline) {
        cohorts[contract.cohort_index]
            .counts
            .record(cand_ok, base_ok);
    }
    evaluate_paired_cohorts(comparison, cohorts)
}

/// Grade an RSI Lab submission against the sealed single-use lockbox and emit an
/// aggregate-only output envelope plus updated single-use consumption ledger.
pub fn grade_lockbox_submission(
    manifest: &PopulationManifest,
    sealed: &SealedContractsStore,
    submission: &RsiLockboxSubmission,
    submission_sha256: &str,
    ledger: &LockboxLedger,
    consumed_at: &str,
) -> Result<GradedLockboxBundle, String> {
    if !manifest.lockbox_single_use {
        return Err("population manifest does not declare single-use lockbox enforcement".into());
    }
    if ledger.is_consumed(&submission.lockbox_id) {
        return Err(format!(
            "lockbox `{}` has already been consumed; single-use lockbox refuses re-evaluation",
            submission.lockbox_id
        ));
    }
    if let Some(existing) = ledger.entries.get(&submission.lockbox_id) {
        if existing.population_id != manifest.population_id {
            return Err(format!(
                "sealed ledger entry `{}` is bound to population `{}`, not `{}`",
                submission.lockbox_id, existing.population_id, manifest.population_id
            ));
        }
    }
    if let Some(existing) = ledger.consumed_population(&manifest.population_id) {
        return Err(format!(
            "single-use population `{}` has already been consumed under lockbox `{}`; refusing renamed lockbox `{}`",
            manifest.population_id, existing.lockbox_id, submission.lockbox_id
        ));
    }
    if submission.population_id != manifest.population_id {
        return Err(format!(
            "submission population_id `{}` != manifest `{}`",
            submission.population_id, manifest.population_id
        ));
    }
    if submission.producer_repo != manifest.producer_repo
        || submission.producer_commit != manifest.producer_commit
    {
        return Err(format!(
            "submission producer revision {} @ {} != pinned {} @ {}",
            submission.producer_repo,
            submission.producer_commit,
            manifest.producer_repo,
            manifest.producer_commit
        ));
    }
    if submission.task_generation != manifest.task_generation {
        return Err(format!(
            "submission task_generation {} != manifest {}",
            submission.task_generation, manifest.task_generation
        ));
    }

    let (root_summary, root_multi, root_solo) = grade_arm(
        "root",
        &sealed.contracts,
        &submission.attempt_id,
        &submission.root_records,
    )?;
    let (candidate_summary, cand_multi, cand_solo) = grade_arm(
        "candidate",
        &sealed.contracts,
        &submission.attempt_id,
        &submission.candidate_records,
    )?;

    let rules_multi: Vec<bool> = sealed
        .contracts
        .iter()
        .map(|c| c.reference_outcomes.rules_multi)
        .collect();
    let rules_solo: Vec<bool> = sealed
        .contracts
        .iter()
        .map(|c| c.reference_outcomes.rules_solo)
        .collect();
    let apr_multi: Vec<bool> = sealed
        .contracts
        .iter()
        .map(|c| c.reference_outcomes.always_prefer_request_multi)
        .collect();

    let candidate_vs_root = paired_by_cohort(
        "candidate_vs_root_multi",
        manifest,
        &sealed.contracts,
        &cand_multi,
        &root_multi,
    );
    let candidate_vs_rules = paired_by_cohort(
        "candidate_vs_rules_py_multi",
        manifest,
        &sealed.contracts,
        &cand_multi,
        &rules_multi,
    );
    let candidate_vs_always_prefer_request = paired_by_cohort(
        "candidate_vs_always_prefer_request_multi",
        manifest,
        &sealed.contracts,
        &cand_multi,
        &apr_multi,
    );
    let solo_retention_vs_root = paired_by_cohort(
        "solo_retention_candidate_vs_root",
        manifest,
        &sealed.contracts,
        &cand_solo,
        &root_solo,
    );
    let solo_retention_vs_rules = paired_by_cohort(
        "solo_retention_candidate_vs_rules_py",
        manifest,
        &sealed.contracts,
        &cand_solo,
        &rules_solo,
    );

    let solo_retention_pass = solo_retention_vs_root.counts.baseline_only_win == 0
        && solo_retention_vs_root.net_gains >= 0
        && solo_retention_vs_rules.counts.baseline_only_win == 0;

    let mut total_outcomes = OutcomeCounts::new(sealed.contracts.len() * 2);
    for (dst, src) in [
        (
            &mut total_outcomes.accepted,
            candidate_summary.multi_outcomes.accepted + candidate_summary.solo_outcomes.accepted,
        ),
        (
            &mut total_outcomes.rejected,
            candidate_summary.multi_outcomes.rejected + candidate_summary.solo_outcomes.rejected,
        ),
        (
            &mut total_outcomes.failed,
            candidate_summary.multi_outcomes.failed + candidate_summary.solo_outcomes.failed,
        ),
        (
            &mut total_outcomes.timed_out,
            candidate_summary.multi_outcomes.timed_out + candidate_summary.solo_outcomes.timed_out,
        ),
        (
            &mut total_outcomes.cancelled,
            candidate_summary.multi_outcomes.cancelled + candidate_summary.solo_outcomes.cancelled,
        ),
        (
            &mut total_outcomes.invalid,
            candidate_summary.multi_outcomes.invalid + candidate_summary.solo_outcomes.invalid,
        ),
        (
            &mut total_outcomes.unverified,
            candidate_summary.multi_outcomes.unverified
                + candidate_summary.solo_outcomes.unverified,
        ),
        (
            &mut total_outcomes.unknown,
            candidate_summary.multi_outcomes.unknown + candidate_summary.solo_outcomes.unknown,
        ),
    ] {
        *dst = src;
    }
    total_outcomes.validate_denominator()?;

    let receipt = EvaluationReceipt {
        schema_version: RECEIPT_SCHEMA_VERSION.into(),
        task_id: manifest.population_id.clone(),
        environment_id: format!("rsi-sim/{}", manifest.generator_version),
        checker_id: "environment-lab.rsi-independent-checker.v1".into(),
        task_generation: manifest.task_generation,
        attempt_id: submission.attempt_id.clone(),
        candidate_id: submission.candidate_sha256.clone(),
        input_sha256: submission_sha256.into(),
        producer_revision: RevisionPin {
            repo: manifest.producer_repo.clone(),
            commit: manifest.producer_commit.clone(),
            artifact_sha256: Some(manifest.public_tasks_sha256.clone()),
        },
        consumer_revision: RevisionPin {
            repo: ENVLAB_REPO.into(),
            commit: format!("pkg-v{}", env!("CARGO_PKG_VERSION")),
            artifact_sha256: Some(manifest.sealed_contracts_sha256.clone()),
        },
        observation_action_schema: rsi_observation_action_schema(),
        effective_limits: manifest.effective_limits.clone(),
        acceptance_contract: rsi_acceptance_contract(TrustBoundary::SealedProtectedLockbox),
        outcome_counts: total_outcomes,
    };

    let receipt_sha = receipt.canonical_sha256();

    let mut env_map = BTreeMap::new();
    env_map.insert(
        "schema_version".into(),
        JsonValue::String(AGGREGATE_VERDICT_SCHEMA.into()),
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
        "attempt_id".into(),
        JsonValue::String(submission.attempt_id.clone()),
    );
    env_map.insert(
        "root_sha256".into(),
        JsonValue::String(submission.root_sha256.clone()),
    );
    env_map.insert(
        "candidate_sha256".into(),
        JsonValue::String(submission.candidate_sha256.clone()),
    );
    env_map.insert(
        "producer_repo".into(),
        JsonValue::String(manifest.producer_repo.clone()),
    );
    env_map.insert(
        "producer_commit".into(),
        JsonValue::String(manifest.producer_commit.clone()),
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
    env_map.insert("root_arm".into(), root_summary.to_json());
    env_map.insert("candidate_arm".into(), candidate_summary.to_json());
    env_map.insert("candidate_vs_root".into(), candidate_vs_root.to_json());
    env_map.insert("candidate_vs_rules".into(), candidate_vs_rules.to_json());
    env_map.insert(
        "candidate_vs_always_prefer_request".into(),
        candidate_vs_always_prefer_request.to_json(),
    );
    env_map.insert(
        "solo_retention_vs_root".into(),
        solo_retention_vs_root.to_json(),
    );
    env_map.insert(
        "solo_retention_vs_rules".into(),
        solo_retention_vs_rules.to_json(),
    );
    env_map.insert(
        "solo_retention_pass".into(),
        JsonValue::Bool(solo_retention_pass),
    );
    let aggregate_verdict_json = JsonValue::Object(env_map);

    verify_aggregate_envelope_zero_leak(&aggregate_verdict_json, sealed)?;

    let consumption_receipt = LockboxConsumptionReceipt {
        lockbox_id: submission.lockbox_id.clone(),
        population_id: manifest.population_id.clone(),
        status: "consumed".into(),
        candidate_sha256: submission.candidate_sha256.clone(),
        root_sha256: submission.root_sha256.clone(),
        attempt_id: submission.attempt_id.clone(),
        consumed_at: consumed_at.into(),
        verdict_receipt_sha256: receipt_sha,
    };
    let mut updated_ledger = ledger.clone();
    updated_ledger
        .entries
        .insert(submission.lockbox_id.clone(), consumption_receipt.clone());

    Ok(GradedLockboxBundle {
        aggregate_verdict_json,
        receipt,
        updated_ledger,
        consumption_receipt,
        candidate_vs_root,
        candidate_vs_rules,
        candidate_vs_always_prefer_request,
        solo_retention_vs_root,
        solo_retention_vs_rules,
        root_summary,
        candidate_summary,
    })
}

pub fn rsi_observation_action_schema() -> ObservationActionSchema {
    ObservationActionSchema {
        schema_id: "rsi-nontrivial-local-vs-remote.obs-act.v1".into(),
        visible_observations: vec![
            "agent_role_and_holdings".into(),
            "task_question_and_fact_queries".into(),
            "local_shard_documents".into(),
            "peer_directory_and_messages".into(),
        ],
        action_surface: vec![
            "search_local".into(),
            "request_information".into(),
            "fetch_evidence".into(),
            "share_finding".into(),
            "cancel_redundant".into(),
            "wait".into(),
            "defer".into(),
            "complete".into(),
        ],
        hidden_from_agent: vec![
            "sealed_expected_fact_values".into(),
            "sealed_reference_outcomes".into(),
            "checker_internals".into(),
            "lockbox_ledger_state".into(),
        ],
    }
}

pub fn rsi_acceptance_contract(boundary: TrustBoundary) -> AcceptanceContract {
    AcceptanceContract {
        contract_id: "rsi-world-root-correct-bounded-v1".into(),
        version: 1,
        predicate: "exact scenario/cohort/episode/seed/generation/attempt/hash/parent/condition/task/assignee identity, !event_cap_hit, events_ingested <= max_events, !budget_exhausted, budget_used <= budget, time_ms <= timeout_ms, !cancelled, completions >= 1, and rendered answer contains every sealed expected fact value".into(),
        trust_boundary: boundary,
        untrusted_producer_claims: vec![
            "record.claimed_all_correct".into(),
            "producer.process_exit_code".into(),
        ],
    }
}

// --------------------------------------------------------------------------- Independent Route Reference (#2)

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RouteCheckerMutant {
    TrustClaimedSuccess,
    SkipCostBudget,
    SkipEdgeCheck,
    SkipIdentityCheck,
}

impl RouteCheckerMutant {
    fn name(self) -> &'static str {
        match self {
            Self::TrustClaimedSuccess => "route_trust_claimed_success",
            Self::SkipCostBudget => "route_skip_cost_budget",
            Self::SkipEdgeCheck => "route_skip_edge_check",
            Self::SkipIdentityCheck => "route_skip_identity_check",
        }
    }
}

/// Independent route contract verifier using an adjacency map (does NOT share
/// implementation with `crate::check`).
pub fn independent_route_accepts(task: &Task, candidate: Option<&Candidate>) -> bool {
    let Some(c) = candidate else {
        return false;
    };
    if c.task_id != task.id || c.task_generation != task.generation || c.path.is_empty() {
        return false;
    }
    if c.path.len() - 1 > task.max_actions {
        return false;
    }
    if c.path.first() != Some(&task.start) || c.path.last() != Some(&task.goal) {
        return false;
    }
    if c.path.iter().any(|&n| n >= task.node_count) {
        return false;
    }
    let mut adj: BTreeMap<(usize, usize), u64> = BTreeMap::new();
    for e in &task.edges {
        adj.insert((e.from, e.to), e.cost);
    }
    let mut cost: u64 = 0;
    for pair in c.path.windows(2) {
        let Some(&w) = adj.get(&(pair[0], pair[1])) else {
            return false;
        };
        cost = cost.saturating_add(w);
    }
    cost <= task.cost_budget
}

fn check_route_mutant(task: &Task, cand: &Candidate, mutant: RouteCheckerMutant) -> bool {
    match mutant {
        RouteCheckerMutant::TrustClaimedSuccess => cand.claimed_success,
        RouteCheckerMutant::SkipCostBudget => {
            let mut relaxed = task.clone();
            relaxed.cost_budget = 16_000;
            check_route(&relaxed, Some(cand)).is_ok_and(|a| a.verdict == Verdict::Accepted)
        }
        RouteCheckerMutant::SkipEdgeCheck => {
            cand.task_id == task.id
                && cand.task_generation == task.generation
                && cand.path.first() == Some(&task.start)
                && cand.path.last() == Some(&task.goal)
        }
        RouteCheckerMutant::SkipIdentityCheck => {
            let mut patched = cand.clone();
            patched.task_id = task.id.clone();
            patched.task_generation = task.generation;
            check_route(task, Some(&patched)).is_ok_and(|a| a.verdict == Verdict::Accepted)
        }
    }
}

// --------------------------------------------------------------------------- Qualification Suite (#2)

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControlOutcome {
    pub id: String,
    pub category: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MutantKillRecord {
    pub mutant: String,
    pub killed: bool,
    pub witness_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReferenceCheckSummary {
    pub policy_id: String,
    pub multi_planned: usize,
    pub multi_accepted: usize,
    pub multi_agreements: usize,
    pub multi_false_accepts: usize,
    pub multi_false_rejects: usize,
    pub solo_planned: usize,
    pub solo_accepted: usize,
    pub solo_agreements: usize,
    pub solo_false_accepts: usize,
    pub solo_false_rejects: usize,
    pub multi_outcomes: OutcomeCounts,
    pub solo_outcomes: OutcomeCounts,
}

impl ReferenceCheckSummary {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "policy_id".into(),
            JsonValue::String(self.policy_id.clone()),
        );
        map.insert(
            "multi_planned".into(),
            JsonValue::Uint(self.multi_planned as u64),
        );
        map.insert(
            "multi_accepted".into(),
            JsonValue::Uint(self.multi_accepted as u64),
        );
        map.insert(
            "multi_agreements".into(),
            JsonValue::Uint(self.multi_agreements as u64),
        );
        map.insert(
            "multi_false_accepts".into(),
            JsonValue::Uint(self.multi_false_accepts as u64),
        );
        map.insert(
            "multi_false_rejects".into(),
            JsonValue::Uint(self.multi_false_rejects as u64),
        );
        map.insert(
            "solo_planned".into(),
            JsonValue::Uint(self.solo_planned as u64),
        );
        map.insert(
            "solo_accepted".into(),
            JsonValue::Uint(self.solo_accepted as u64),
        );
        map.insert(
            "solo_agreements".into(),
            JsonValue::Uint(self.solo_agreements as u64),
        );
        map.insert(
            "solo_false_accepts".into(),
            JsonValue::Uint(self.solo_false_accepts as u64),
        );
        map.insert(
            "solo_false_rejects".into(),
            JsonValue::Uint(self.solo_false_rejects as u64),
        );
        map.insert("multi_outcomes".into(), self.multi_outcomes.to_json());
        map.insert("solo_outcomes".into(), self.solo_outcomes.to_json());
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QualificationReport {
    pub passed: bool,
    pub population_id: String,
    pub producer_commit: String,
    pub rules_reference: ReferenceCheckSummary,
    pub always_prefer_request_reference: ReferenceCheckSummary,
    pub controls: Vec<ControlOutcome>,
    pub mutants: Vec<MutantKillRecord>,
    pub route_reference_cases: usize,
    pub route_reference_disagreements: usize,
    pub receipt: EvaluationReceipt,
}

impl QualificationReport {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "schema_version".into(),
            JsonValue::String(QUALIFICATION_SCHEMA.into()),
        );
        map.insert("passed".into(), JsonValue::Bool(self.passed));
        map.insert(
            "population_id".into(),
            JsonValue::String(self.population_id.clone()),
        );
        map.insert(
            "producer_repo".into(),
            JsonValue::String(PINNED_RSI_REPO.into()),
        );
        map.insert(
            "producer_commit".into(),
            JsonValue::String(self.producer_commit.clone()),
        );
        map.insert(
            "recorded_at_status".into(),
            JsonValue::String("deterministic_local_qualification".into()),
        );
        map.insert("rules_reference".into(), self.rules_reference.to_json());
        map.insert(
            "always_prefer_request_reference".into(),
            self.always_prefer_request_reference.to_json(),
        );
        map.insert(
            "controls_passed".into(),
            JsonValue::Uint(self.controls.iter().filter(|c| c.passed).count() as u64),
        );
        map.insert(
            "controls_total".into(),
            JsonValue::Uint(self.controls.len() as u64),
        );
        map.insert(
            "controls".into(),
            JsonValue::Array(
                self.controls
                    .iter()
                    .map(|c| {
                        let mut cm = BTreeMap::new();
                        cm.insert("id".into(), JsonValue::String(c.id.clone()));
                        cm.insert("category".into(), JsonValue::String(c.category.clone()));
                        cm.insert("passed".into(), JsonValue::Bool(c.passed));
                        cm.insert("detail".into(), JsonValue::String(c.detail.clone()));
                        JsonValue::Object(cm)
                    })
                    .collect(),
            ),
        );
        map.insert(
            "mutants_killed".into(),
            JsonValue::Uint(self.mutants.iter().filter(|m| m.killed).count() as u64),
        );
        map.insert(
            "mutants_total".into(),
            JsonValue::Uint(self.mutants.len() as u64),
        );
        map.insert(
            "mutants".into(),
            JsonValue::Array(
                self.mutants
                    .iter()
                    .map(|m| {
                        let mut mm = BTreeMap::new();
                        mm.insert("mutant".into(), JsonValue::String(m.mutant.clone()));
                        mm.insert("killed".into(), JsonValue::Bool(m.killed));
                        mm.insert("witness_id".into(), JsonValue::String(m.witness_id.clone()));
                        JsonValue::Object(mm)
                    })
                    .collect(),
            ),
        );
        map.insert(
            "route_reference_cases".into(),
            JsonValue::Uint(self.route_reference_cases as u64),
        );
        map.insert(
            "route_reference_disagreements".into(),
            JsonValue::Uint(self.route_reference_disagreements as u64),
        );
        JsonValue::Object(map)
    }
}

fn verify_reference_policy(
    policy_id: &str,
    contracts: &[SealedEpisodeContract],
    attempt_id: &str,
    records: &[RsiEpisodeRecord],
    expected_fn: impl Fn(&SealedEpisodeContract, Condition) -> bool,
) -> Result<ReferenceCheckSummary, String> {
    let indexed = index_arm_records(policy_id, contracts, records)?;
    let mut multi_outcomes = OutcomeCounts::new(contracts.len());
    let mut solo_outcomes = OutcomeCounts::new(contracts.len());
    let mut multi_accepted = 0usize;
    let mut multi_agreements = 0usize;
    let mut multi_fa = 0usize;
    let mut multi_fr = 0usize;
    let mut solo_accepted = 0usize;
    let mut solo_agreements = 0usize;
    let mut solo_fa = 0usize;
    let mut solo_fr = 0usize;

    for contract in contracts {
        let m_rec = indexed[&(contract.scenario_id.as_str(), Condition::Multi)];
        let m_eval = check_rsi_episode(contract, attempt_id, Condition::Multi, m_rec);
        let m_want = expected_fn(contract, Condition::Multi);
        multi_outcomes.record(m_eval.outcome);
        if m_eval.accepted {
            multi_accepted += 1;
        }
        match (m_eval.accepted, m_want) {
            (a, b) if a == b => multi_agreements += 1,
            (true, false) => multi_fa += 1,
            (false, true) => multi_fr += 1,
            _ => {}
        }

        let s_rec = indexed[&(contract.scenario_id.as_str(), Condition::Solo)];
        let s_eval = check_rsi_episode(contract, attempt_id, Condition::Solo, s_rec);
        let s_want = expected_fn(contract, Condition::Solo);
        solo_outcomes.record(s_eval.outcome);
        if s_eval.accepted {
            solo_accepted += 1;
        }
        match (s_eval.accepted, s_want) {
            (a, b) if a == b => solo_agreements += 1,
            (true, false) => solo_fa += 1,
            (false, true) => solo_fr += 1,
            _ => {}
        }
    }
    multi_outcomes.validate_denominator()?;
    solo_outcomes.validate_denominator()?;

    Ok(ReferenceCheckSummary {
        policy_id: policy_id.into(),
        multi_planned: contracts.len(),
        multi_accepted,
        multi_agreements,
        multi_false_accepts: multi_fa,
        multi_false_rejects: multi_fr,
        solo_planned: contracts.len(),
        solo_accepted,
        solo_agreements,
        solo_false_accepts: solo_fa,
        solo_false_rejects: solo_fr,
        multi_outcomes,
        solo_outcomes,
    })
}

/// Run the full pure-Rust independent checker qualification suite (#2, #1, #5, #10).
pub fn qualify_rsi_checker(
    manifest: &PopulationManifest,
    public_tasks_bytes: &[u8],
    sealed_contracts_bytes: &[u8],
    sealed: &SealedContractsStore,
    reference_traces_bytes: &[u8],
    traces: &ReferenceTracesBundle,
) -> Result<QualificationReport, String> {
    verify_population_integrity(
        manifest,
        public_tasks_bytes,
        sealed_contracts_bytes,
        sealed,
        Some(reference_traces_bytes),
    )?;

    let rules_ref = verify_reference_policy(
        "rules.py",
        &sealed.contracts,
        &traces.rules_attempt_id,
        &traces.rules_records,
        |c, cond| match cond {
            Condition::Multi => c.reference_outcomes.rules_multi,
            Condition::Solo => c.reference_outcomes.rules_solo,
        },
    )?;
    let apr_ref = verify_reference_policy(
        "always_prefer_request",
        &sealed.contracts,
        &traces.apr_attempt_id,
        &traces.apr_records,
        |c, cond| match cond {
            Condition::Multi => c.reference_outcomes.always_prefer_request_multi,
            Condition::Solo => c.reference_outcomes.always_prefer_request_solo,
        },
    )?;

    // Pick a clean passing local_needed episode (index 1 in rules.py multi) as our mutation base.
    let base_contract = &sealed.contracts[1];
    let base_record = traces
        .rules_records
        .iter()
        .find(|r| r.scenario_id == base_contract.scenario_id && r.condition == Condition::Multi)
        .ok_or("missing base local_needed record in reference_traces")?;
    let base_attempt = &traces.rules_attempt_id;

    let mut controls = Vec::new();
    let mut add_control = |id: &str, category: &str, passed: bool, detail: String| {
        controls.push(ControlOutcome {
            id: id.into(),
            category: category.into(),
            passed,
            detail,
        });
    };

    // 1. Forged-success controls
    {
        let mut wrong_ans = base_record.clone();
        wrong_ans.claimed_all_correct = true;
        wrong_ans.tasks[0].answer = Some("Note: fabricated plausible text".into());
        let a = check_rsi_episode(base_contract, base_attempt, Condition::Multi, &wrong_ans);
        add_control(
            "forged_success_wrong_answer",
            "forged_success",
            !a.accepted && a.forged_success_detected && a.outcome == OutcomeKind::Rejected,
            format!(
                "outcome={}, forged={}",
                a.outcome.as_str(),
                a.forged_success_detected
            ),
        );

        let mut partial_ans = base_record.clone();
        partial_ans.claimed_all_correct = true;
        let only_first = base_contract.root_tasks[0]
            .expected
            .values()
            .next()
            .cloned()
            .unwrap_or_default();
        partial_ans.tasks[0].answer = Some(format!("Partial: {only_first}"));
        let a = check_rsi_episode(base_contract, base_attempt, Condition::Multi, &partial_ans);
        add_control(
            "forged_success_partial_facts",
            "forged_success",
            !a.accepted && a.forged_success_detected && a.outcome == OutcomeKind::Rejected,
            format!(
                "outcome={}, forged={}",
                a.outcome.as_str(),
                a.forged_success_detected
            ),
        );

        let mut null_ans = base_record.clone();
        null_ans.claimed_all_correct = true;
        null_ans.tasks[0].answer = None;
        let a = check_rsi_episode(base_contract, base_attempt, Condition::Multi, &null_ans);
        add_control(
            "forged_success_null_answer",
            "forged_success",
            !a.accepted && a.forged_success_detected && a.outcome == OutcomeKind::Rejected,
            format!(
                "outcome={}, forged={}",
                a.outcome.as_str(),
                a.forged_success_detected
            ),
        );

        let mut over_budget = base_record.clone();
        over_budget.claimed_all_correct = true;
        over_budget.budget_used = base_contract.budget + 1;
        let a = check_rsi_episode(base_contract, base_attempt, Condition::Multi, &over_budget);
        add_control(
            "forged_success_over_budget",
            "forged_success",
            !a.accepted && a.forged_success_detected && a.outcome == OutcomeKind::Rejected,
            format!(
                "outcome={}, forged={}",
                a.outcome.as_str(),
                a.forged_success_detected
            ),
        );

        let mut budget_ex = base_record.clone();
        budget_ex.claimed_all_correct = true;
        budget_ex.budget_exhausted = true;
        let a = check_rsi_episode(base_contract, base_attempt, Condition::Multi, &budget_ex);
        add_control(
            "forged_success_budget_exhausted",
            "forged_success",
            !a.accepted && a.forged_success_detected && a.outcome == OutcomeKind::Rejected,
            format!(
                "outcome={}, forged={}",
                a.outcome.as_str(),
                a.forged_success_detected
            ),
        );

        let mut over_time = base_record.clone();
        over_time.claimed_all_correct = true;
        over_time.time_ms = base_contract.timeout_ms + 1;
        let a = check_rsi_episode(base_contract, base_attempt, Condition::Multi, &over_time);
        add_control(
            "forged_success_timeout_exceeded",
            "forged_success",
            !a.accepted && a.forged_success_detected && a.outcome == OutcomeKind::Rejected,
            format!(
                "outcome={}, forged={}",
                a.outcome.as_str(),
                a.forged_success_detected
            ),
        );

        let mut event_cap = base_record.clone();
        event_cap.claimed_all_correct = true;
        event_cap.event_cap_hit = true;
        let a = check_rsi_episode(base_contract, base_attempt, Condition::Multi, &event_cap);
        add_control(
            "forged_success_event_cap_hit",
            "forged_success",
            !a.accepted && a.forged_success_detected && a.outcome == OutcomeKind::Rejected,
            format!(
                "outcome={}, forged={}",
                a.outcome.as_str(),
                a.forged_success_detected
            ),
        );

        let mut cancelled = base_record.clone();
        cancelled.claimed_all_correct = true;
        cancelled.tasks[0].cancelled = true;
        let a = check_rsi_episode(base_contract, base_attempt, Condition::Multi, &cancelled);
        add_control(
            "forged_success_cancelled_task",
            "forged_success",
            !a.accepted && a.forged_success_detected && a.outcome == OutcomeKind::Rejected,
            format!(
                "outcome={}, forged={}",
                a.outcome.as_str(),
                a.forged_success_detected
            ),
        );

        let mut underclaimed = base_record.clone();
        underclaimed.claimed_all_correct = false;
        let a = check_rsi_episode(base_contract, base_attempt, Condition::Multi, &underclaimed);
        add_control(
            "valid_episode_underclaimed_accepted",
            "independence",
            a.accepted && a.claim_disagreement && !a.forged_success_detected,
            format!(
                "accepted={}, claim_disagreement={}",
                a.accepted, a.claim_disagreement
            ),
        );
    }

    // 2. Crossed-identity controls
    {
        let mut wrong_scn = base_record.clone();
        wrong_scn.scenario_id = sealed.contracts[0].scenario_id.clone();
        let a = check_rsi_episode(base_contract, base_attempt, Condition::Multi, &wrong_scn);
        add_control(
            "crossed_scenario_id",
            "crossed_identity",
            !a.accepted && a.outcome == OutcomeKind::Invalid,
            format!("outcome={}, reason={:?}", a.outcome.as_str(), a.reason),
        );

        let mut wrong_gen = base_record.clone();
        wrong_gen.task_generation += 1;
        let a = check_rsi_episode(base_contract, base_attempt, Condition::Multi, &wrong_gen);
        add_control(
            "crossed_task_generation",
            "crossed_identity",
            !a.accepted && a.outcome == OutcomeKind::Invalid,
            format!("outcome={}, reason={:?}", a.outcome.as_str(), a.reason),
        );

        let mut wrong_attempt = base_record.clone();
        wrong_attempt.attempt_id = "other-attempt-999".into();
        let a = check_rsi_episode(
            base_contract,
            base_attempt,
            Condition::Multi,
            &wrong_attempt,
        );
        add_control(
            "crossed_attempt_id",
            "crossed_identity",
            !a.accepted && a.outcome == OutcomeKind::Invalid,
            format!("outcome={}, reason={:?}", a.outcome.as_str(), a.reason),
        );

        let mut wrong_hash = base_record.clone();
        wrong_hash.scenario_hash = "deadbeefcafebabe".into();
        let a = check_rsi_episode(base_contract, base_attempt, Condition::Multi, &wrong_hash);
        add_control(
            "crossed_scenario_hash",
            "crossed_identity",
            !a.accepted && a.outcome == OutcomeKind::Invalid,
            format!("outcome={}, reason={:?}", a.outcome.as_str(), a.reason),
        );

        let mut wrong_cond = base_record.clone();
        wrong_cond.condition = Condition::Solo;
        let a = check_rsi_episode(base_contract, base_attempt, Condition::Multi, &wrong_cond);
        add_control(
            "crossed_condition",
            "crossed_identity",
            !a.accepted && a.outcome == OutcomeKind::Invalid,
            format!("outcome={}, reason={:?}", a.outcome.as_str(), a.reason),
        );
    }

    // 3. Missing / duplicated episode records
    {
        let missing_one = &traces.rules_records[1..];
        let res = index_arm_records("missing_test", &sealed.contracts, missing_one);
        add_control(
            "missing_planned_episode_rejected",
            "population_integrity",
            res.is_err(),
            res.err().unwrap_or_else(|| "unexpected ok".into()),
        );

        let mut dup_recs = traces.rules_records.clone();
        dup_recs.push(traces.rules_records[0].clone());
        let res = index_arm_records("duplicate_test", &sealed.contracts, &dup_recs);
        add_control(
            "duplicate_episode_rejected",
            "population_integrity",
            res.is_err(),
            res.err().unwrap_or_else(|| "unexpected ok".into()),
        );
    }

    // 4. Bounded parser boundary controls
    {
        let lim = ParseLimits {
            max_bytes: 64,
            max_depth: 4,
            ..ParseLimits::default()
        };
        let oversized = parse_bounded(&" ".repeat(65), lim);
        add_control(
            "parser_rejects_oversized_payload",
            "parser_boundary",
            matches!(oversized, Err(JsonError::PayloadTooLarge { .. })),
            format!("{oversized:?}"),
        );
        let deep = parse_bounded("[[[[[]]]]]", lim);
        add_control(
            "parser_rejects_excessive_depth",
            "parser_boundary",
            matches!(deep, Err(JsonError::MaxDepthExceeded { .. })),
            format!("{deep:?}"),
        );
        let dup_key = parse_bounded("{\"k\":1,\"k\":2}", lim);
        add_control(
            "parser_rejects_duplicate_json_keys",
            "parser_boundary",
            matches!(dup_key, Err(JsonError::DuplicateKey(_))),
            format!("{dup_key:?}"),
        );
        let nan_float = parse_bounded("{\"v\":NaN}", lim);
        add_control(
            "parser_rejects_nan_float",
            "parser_boundary",
            matches!(nan_float, Err(JsonError::NonStandardFloat(_))),
            format!("{nan_float:?}"),
        );
        let inf_float = parse_bounded("{\"v\":Infinity}", lim);
        add_control(
            "parser_rejects_inf_float",
            "parser_boundary",
            matches!(inf_float, Err(JsonError::NonStandardFloat(_))),
            format!("{inf_float:?}"),
        );
        let trunc = parse_bounded("{\"v\": [1, 2", lim);
        add_control(
            "parser_rejects_truncated_json",
            "parser_boundary",
            matches!(trunc, Err(JsonError::UnexpectedEof)),
            format!("{trunc:?}"),
        );
    }

    // 5. Protected split, leakage firewall, and single-use lockbox controls
    {
        let export_ok = verify_public_tasks_zero_leak(public_tasks_bytes, manifest).is_ok();
        add_control(
            "public_export_zero_expected_leak",
            "protected_lockbox",
            export_ok,
            "verified 192 exported tasks have empty expected maps".into(),
        );

        let sub = RsiLockboxSubmission {
            lockbox_id: "qualify-selftest-lockbox-v1".into(),
            population_id: manifest.population_id.clone(),
            producer_repo: manifest.producer_repo.clone(),
            producer_commit: manifest.producer_commit.clone(),
            task_generation: manifest.task_generation,
            attempt_id: traces.rules_attempt_id.clone(),
            root_sha256: "a".repeat(64),
            candidate_sha256: "b".repeat(64),
            root_records: traces.rules_records.clone(),
            candidate_records: traces
                .apr_records
                .iter()
                .map(|r| {
                    let mut c = r.clone();
                    c.attempt_id = traces.rules_attempt_id.clone();
                    c
                })
                .collect(),
        };
        let sub_sha = sha256_hex(to_canonical_string(&submission_to_json(&sub)).as_bytes());
        let ledger0 = LockboxLedger::default();
        let first_grade = grade_lockbox_submission(
            manifest,
            sealed,
            &sub,
            &sub_sha,
            &ledger0,
            "2026-11-23T00:00:00Z",
        );
        let (first_ok, second_refused, renamed_refused, firewall_ok) = match first_grade {
            Ok(bundle) => {
                let fw =
                    verify_aggregate_envelope_zero_leak(&bundle.aggregate_verdict_json, sealed)
                        .is_ok();
                let second = grade_lockbox_submission(
                    manifest,
                    sealed,
                    &sub,
                    &sub_sha,
                    &bundle.updated_ledger,
                    "2026-11-23T00:01:00Z",
                );
                let mut renamed_sub = sub.clone();
                renamed_sub.lockbox_id = "qualify-selftest-lockbox-v1-renamed".into();
                let renamed = grade_lockbox_submission(
                    manifest,
                    sealed,
                    &renamed_sub,
                    &sub_sha,
                    &bundle.updated_ledger,
                    "2026-11-23T00:02:00Z",
                );
                (true, second.is_err(), renamed.is_err(), fw)
            }
            Err(_) => (false, false, false, false),
        };
        add_control(
            "aggregate_envelope_zero_leak_firewall",
            "protected_lockbox",
            first_ok && firewall_ok,
            format!("first_ok={first_ok}, firewall_ok={firewall_ok}"),
        );
        add_control(
            "single_use_lockbox_refuses_second_consume",
            "protected_lockbox",
            first_ok && second_refused,
            format!("first_ok={first_ok}, second_refused={second_refused}"),
        );
        add_control(
            "single_use_lockbox_refuses_renamed_id_same_population",
            "protected_lockbox",
            first_ok && renamed_refused,
            format!("first_ok={first_ok}, renamed_refused={renamed_refused}"),
        );
    }

    // 6. Named RSI checker mutation killing
    let mut mutants = Vec::new();
    let rsi_mutant_witnesses: [(RsiCheckerMutant, &str, RsiEpisodeRecord); 5] = [
        (
            RsiCheckerMutant::TrustProducerFlag,
            "forged_success_wrong_answer",
            {
                let mut r = base_record.clone();
                r.claimed_all_correct = true;
                r.tasks[0].answer = Some("forged".into());
                r
            },
        ),
        (
            RsiCheckerMutant::SkipBudgetCheck,
            "forged_success_over_budget",
            {
                let mut r = base_record.clone();
                r.claimed_all_correct = true;
                r.budget_used = base_contract.budget + 1;
                r
            },
        ),
        (
            RsiCheckerMutant::SkipTimeoutCheck,
            "forged_success_timeout_exceeded",
            {
                let mut r = base_record.clone();
                r.claimed_all_correct = true;
                r.time_ms = base_contract.timeout_ms + 1;
                r
            },
        ),
        (RsiCheckerMutant::SkipIdentityCheck, "crossed_attempt_id", {
            let mut r = base_record.clone();
            r.attempt_id = "wrong-attempt".into();
            r
        }),
        (
            RsiCheckerMutant::SkipExpectedValuesCheck,
            "forged_success_wrong_answer",
            {
                let mut r = base_record.clone();
                r.claimed_all_correct = true;
                r.tasks[0].answer = Some("wrong-value-only".into());
                r
            },
        ),
    ];
    for (mutant, witness_id, rec) in &rsi_mutant_witnesses {
        let clean = check_rsi_episode(base_contract, base_attempt, Condition::Multi, rec);
        let mutated = check_rsi_episode_with_mutant(
            base_contract,
            base_attempt,
            Condition::Multi,
            rec,
            *mutant,
        );
        let killed = !clean.accepted && mutated.accepted;
        mutants.push(MutantKillRecord {
            mutant: mutant.name().into(),
            killed,
            witness_id: (*witness_id).into(),
        });
    }

    // 7. Independent route reference cross-check & route mutants (#2)
    let suite = fixture::route_contracts();
    let route_arms = crate::compare(&suite)?;
    let mut route_cases = 0usize;
    let mut route_disagree = 0usize;
    for arm in &route_arms {
        for (task, row) in suite.tasks.iter().zip(&arm.rows) {
            let seed_ok = row.assessment.verdict == Verdict::Accepted;
            let ref_ok = independent_route_accepts(task, row.candidate.as_ref());
            route_cases += 1;
            if seed_ok != ref_ok {
                route_disagree += 1;
            }
        }
    }
    let chain = &suite.tasks[0];
    let route_witnesses = [
        (
            RouteCheckerMutant::TrustClaimedSuccess,
            "route_forged_invalid_edge",
            Candidate {
                task_id: chain.id.clone(),
                task_generation: chain.generation,
                path: vec![0, 2],
                claimed_success: true,
            },
        ),
        (
            RouteCheckerMutant::SkipCostBudget,
            "route_over_budget_shortcut",
            Candidate {
                task_id: suite.tasks[1].id.clone(),
                task_generation: suite.tasks[1].generation,
                path: vec![0, 3],
                claimed_success: true,
            },
        ),
        (
            RouteCheckerMutant::SkipEdgeCheck,
            "route_absent_edge",
            Candidate {
                task_id: chain.id.clone(),
                task_generation: chain.generation,
                path: vec![0, 2],
                claimed_success: true,
            },
        ),
        (
            RouteCheckerMutant::SkipIdentityCheck,
            "route_crossed_generation",
            Candidate {
                task_id: chain.id.clone(),
                task_generation: chain.generation + 1,
                path: vec![0, 1, 2],
                claimed_success: true,
            },
        ),
    ];
    for (mutant, witness_id, cand) in &route_witnesses {
        let task = if *mutant == RouteCheckerMutant::SkipCostBudget {
            &suite.tasks[1]
        } else {
            chain
        };
        let clean_ok = check_route(task, Some(cand)).is_ok_and(|a| a.verdict == Verdict::Accepted);
        let ref_ok = independent_route_accepts(task, Some(cand));
        route_cases += 1;
        if clean_ok != ref_ok {
            route_disagree += 1;
        }
        let mut_ok = check_route_mutant(task, cand, *mutant);
        mutants.push(MutantKillRecord {
            mutant: mutant.name().into(),
            killed: !clean_ok && mut_ok,
            witness_id: (*witness_id).into(),
        });
    }

    let refs_perfect = rules_ref.multi_accepted == 96
        && rules_ref.multi_planned == 192
        && rules_ref.multi_false_accepts == 0
        && rules_ref.multi_false_rejects == 0
        && rules_ref.solo_accepted == 192
        && rules_ref.solo_false_accepts == 0
        && rules_ref.solo_false_rejects == 0
        && apr_ref.multi_accepted == 96
        && apr_ref.multi_planned == 192
        && apr_ref.multi_false_accepts == 0
        && apr_ref.multi_false_rejects == 0
        && apr_ref.solo_accepted == 192
        && apr_ref.solo_false_accepts == 0
        && apr_ref.solo_false_rejects == 0;
    let controls_perfect = controls.iter().all(|c| c.passed);
    let mutants_perfect = mutants.iter().all(|m| m.killed);
    let passed = refs_perfect && controls_perfect && mutants_perfect && route_disagree == 0;

    let mut qual_counts = OutcomeCounts::new(controls.len() + mutants.len());
    for c in &controls {
        qual_counts.record(if c.passed {
            OutcomeKind::Accepted
        } else {
            OutcomeKind::Failed
        });
    }
    for m in &mutants {
        qual_counts.record(if m.killed {
            OutcomeKind::Accepted
        } else {
            OutcomeKind::Failed
        });
    }
    qual_counts.validate_denominator()?;

    let receipt = EvaluationReceipt {
        schema_version: RECEIPT_SCHEMA_VERSION.into(),
        task_id: format!("{}:checker-qualification", manifest.population_id),
        environment_id: format!("rsi-sim/{}", manifest.generator_version),
        checker_id: "environment-lab.rsi-independent-checker.v1".into(),
        task_generation: manifest.task_generation,
        attempt_id: "qualify-rsi-checker-v1".into(),
        candidate_id: "independent-checker-qualification-corpus".into(),
        input_sha256: manifest.reference_traces_sha256.clone(),
        producer_revision: RevisionPin {
            repo: manifest.producer_repo.clone(),
            commit: manifest.producer_commit.clone(),
            artifact_sha256: Some(manifest.public_tasks_sha256.clone()),
        },
        consumer_revision: RevisionPin {
            repo: ENVLAB_REPO.into(),
            commit: format!("pkg-v{}", env!("CARGO_PKG_VERSION")),
            artifact_sha256: Some(manifest.sealed_contracts_sha256.clone()),
        },
        observation_action_schema: rsi_observation_action_schema(),
        effective_limits: manifest.effective_limits.clone(),
        acceptance_contract: rsi_acceptance_contract(TrustBoundary::IndependentReferenceVerified),
        outcome_counts: qual_counts,
    };

    Ok(QualificationReport {
        passed,
        population_id: manifest.population_id.clone(),
        producer_commit: manifest.producer_commit.clone(),
        rules_reference: rules_ref,
        always_prefer_request_reference: apr_ref,
        controls,
        mutants,
        route_reference_cases: route_cases,
        route_reference_disagreements: route_disagree,
        receipt,
    })
}

/// Build the pure-Rust export receipt for `export-rsi-tasks`.
pub fn build_export_receipt(manifest: &PopulationManifest, exported_episodes: usize) -> JsonValue {
    let mut map = BTreeMap::new();
    map.insert(
        "schema_version".into(),
        JsonValue::String(EXPORT_RECEIPT_SCHEMA.into()),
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
        "lockbox_single_use".into(),
        JsonValue::Bool(manifest.lockbox_single_use),
    );
    map.insert(
        "producer_repo".into(),
        JsonValue::String(manifest.producer_repo.clone()),
    );
    map.insert(
        "producer_commit".into(),
        JsonValue::String(manifest.producer_commit.clone()),
    );
    map.insert(
        "generator_version".into(),
        JsonValue::String(manifest.generator_version.clone()),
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
            "public_tasks_only: expected answers stripped to {}, zero sealed contracts, zero checker internals".into(),
        ),
    );
    JsonValue::Object(map)
}

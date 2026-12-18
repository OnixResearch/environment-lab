//! Versioned task, environment, and checker receipts with explicit trust boundaries (#1).
//! Pure Rust data structures and bounded JSON conversion; zero I/O or clocks.

use std::collections::BTreeMap;

use crate::json::{parse_bounded, to_canonical_string, JsonValue, ParseLimits};
use crate::sha256::sha256_hex;
use crate::{ArmResult, Suite, Verdict};

pub const RECEIPT_SCHEMA_VERSION: &str = "environment-lab.receipt.v2";
pub const PINNED_RSI_REPO: &str = "OnixResearch/rsi-lab";
pub const PINNED_RSI_COMMIT: &str = "8948b339cef809ab329aa8d6fe97968ffa9f9678";
pub const PINNED_RSI_GENERATOR: &str = "rwkv-clm-sim/15";
pub const ENVLAB_REPO: &str = "OnixResearch/environment-lab";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrustBoundary {
    PureSameProcess,
    OwnerReceiptSourceBound,
    SealedProtectedLockbox,
    IndependentReferenceVerified,
    UnverifiedClaim,
}

impl TrustBoundary {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PureSameProcess => "pure_same_process",
            Self::OwnerReceiptSourceBound => "owner_receipt_source_bound",
            Self::SealedProtectedLockbox => "sealed_protected_lockbox",
            Self::IndependentReferenceVerified => "independent_reference_verified",
            Self::UnverifiedClaim => "unverified_claim",
        }
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "pure_same_process" => Ok(Self::PureSameProcess),
            "owner_receipt_source_bound" => Ok(Self::OwnerReceiptSourceBound),
            "sealed_protected_lockbox" => Ok(Self::SealedProtectedLockbox),
            "independent_reference_verified" => Ok(Self::IndependentReferenceVerified),
            "unverified_claim" => Ok(Self::UnverifiedClaim),
            other => Err(format!("unknown trust_boundary `{other}`")),
        }
    }
}

/// Complete 8-state disjoint outcome taxonomy (#1). Missing/unknown outcomes are
/// explicitly preserved and never coerced to `Accepted` or zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutcomeKind {
    Accepted,
    Rejected,
    Failed,
    TimedOut,
    Cancelled,
    Invalid,
    Unverified,
    Unknown,
}

impl OutcomeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Rejected => "rejected",
            Self::Failed => "failed",
            Self::TimedOut => "timed_out",
            Self::Cancelled => "cancelled",
            Self::Invalid => "invalid",
            Self::Unverified => "unverified",
            Self::Unknown => "unknown",
        }
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "accepted" => Ok(Self::Accepted),
            "rejected" => Ok(Self::Rejected),
            "failed" => Ok(Self::Failed),
            "timed_out" => Ok(Self::TimedOut),
            "cancelled" => Ok(Self::Cancelled),
            "invalid" => Ok(Self::Invalid),
            "unverified" => Ok(Self::Unverified),
            "unknown" => Ok(Self::Unknown),
            other => Err(format!("unknown outcome_kind `{other}`")),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OutcomeCounts {
    pub planned: usize,
    pub accepted: usize,
    pub rejected: usize,
    pub failed: usize,
    pub timed_out: usize,
    pub cancelled: usize,
    pub invalid: usize,
    pub unverified: usize,
    pub unknown: usize,
}

impl OutcomeCounts {
    pub fn new(planned: usize) -> Self {
        Self {
            planned,
            ..Self::default()
        }
    }

    pub fn record(&mut self, outcome: OutcomeKind) {
        match outcome {
            OutcomeKind::Accepted => self.accepted += 1,
            OutcomeKind::Rejected => self.rejected += 1,
            OutcomeKind::Failed => self.failed += 1,
            OutcomeKind::TimedOut => self.timed_out += 1,
            OutcomeKind::Cancelled => self.cancelled += 1,
            OutcomeKind::Invalid => self.invalid += 1,
            OutcomeKind::Unverified => self.unverified += 1,
            OutcomeKind::Unknown => self.unknown += 1,
        }
    }

    pub fn accounted(&self) -> usize {
        self.accepted
            + self.rejected
            + self.failed
            + self.timed_out
            + self.cancelled
            + self.invalid
            + self.unverified
            + self.unknown
    }

    pub fn validate_denominator(&self) -> Result<(), String> {
        let accounted = self.accounted();
        if accounted != self.planned {
            return Err(format!(
                "outcome taxonomy denominator mismatch: accounted {accounted} != planned {}",
                self.planned
            ));
        }
        Ok(())
    }

    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("planned".into(), JsonValue::Uint(self.planned as u64));
        map.insert("accepted".into(), JsonValue::Uint(self.accepted as u64));
        map.insert("rejected".into(), JsonValue::Uint(self.rejected as u64));
        map.insert("failed".into(), JsonValue::Uint(self.failed as u64));
        map.insert("timed_out".into(), JsonValue::Uint(self.timed_out as u64));
        map.insert("cancelled".into(), JsonValue::Uint(self.cancelled as u64));
        map.insert("invalid".into(), JsonValue::Uint(self.invalid as u64));
        map.insert("unverified".into(), JsonValue::Uint(self.unverified as u64));
        map.insert("unknown".into(), JsonValue::Uint(self.unknown as u64));
        JsonValue::Object(map)
    }

    pub fn from_json(val: &JsonValue) -> Result<Self, String> {
        let req_usize = |k: &str| -> Result<usize, String> {
            let u = val
                .req_field(k)?
                .as_u64()
                .ok_or_else(|| format!("field `{k}` must be a non-negative integer"))?;
            usize::try_from(u).map_err(|_| format!("field `{k}` overflows usize"))
        };
        let counts = Self {
            planned: req_usize("planned")?,
            accepted: req_usize("accepted")?,
            rejected: req_usize("rejected")?,
            failed: req_usize("failed")?,
            timed_out: req_usize("timed_out")?,
            cancelled: req_usize("cancelled")?,
            invalid: req_usize("invalid")?,
            unverified: req_usize("unverified")?,
            unknown: req_usize("unknown")?,
        };
        counts.validate_denominator()?;
        Ok(counts)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectiveLimits {
    pub timeout_ms: u64,
    pub budget: u64,
    pub max_events: u64,
    pub max_depth: usize,
    pub max_payload_bytes: usize,
}

impl EffectiveLimits {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("timeout_ms".into(), JsonValue::Uint(self.timeout_ms));
        map.insert("budget".into(), JsonValue::Uint(self.budget));
        map.insert("max_events".into(), JsonValue::Uint(self.max_events));
        map.insert("max_depth".into(), JsonValue::Uint(self.max_depth as u64));
        map.insert(
            "max_payload_bytes".into(),
            JsonValue::Uint(self.max_payload_bytes as u64),
        );
        JsonValue::Object(map)
    }

    pub fn from_json(val: &JsonValue) -> Result<Self, String> {
        let req_u64 = |k: &str| -> Result<u64, String> {
            val.req_field(k)?
                .as_u64()
                .ok_or_else(|| format!("limit `{k}` must be a non-negative integer"))
        };
        let max_depth = usize::try_from(req_u64("max_depth")?)
            .map_err(|_| "limit `max_depth` overflows usize".to_string())?;
        let max_payload_bytes = usize::try_from(req_u64("max_payload_bytes")?)
            .map_err(|_| "limit `max_payload_bytes` overflows usize".to_string())?;
        if max_depth == 0 || max_payload_bytes == 0 {
            return Err("effective parser limits must be positive".into());
        }
        Ok(Self {
            timeout_ms: req_u64("timeout_ms")?,
            budget: req_u64("budget")?,
            max_events: req_u64("max_events")?,
            max_depth,
            max_payload_bytes,
        })
    }

    pub fn parse_limits(&self) -> ParseLimits {
        ParseLimits {
            max_bytes: self.max_payload_bytes,
            max_depth: self.max_depth,
            ..ParseLimits::default()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RevisionPin {
    pub repo: String,
    pub commit: String,
    pub artifact_sha256: Option<String>,
}

impl RevisionPin {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("repo".into(), JsonValue::String(self.repo.clone()));
        map.insert("commit".into(), JsonValue::String(self.commit.clone()));
        map.insert(
            "artifact_sha256".into(),
            match &self.artifact_sha256 {
                Some(h) => JsonValue::String(h.clone()),
                None => JsonValue::Null,
            },
        );
        JsonValue::Object(map)
    }

    pub fn from_json(val: &JsonValue) -> Result<Self, String> {
        let repo = val
            .req_field("repo")?
            .as_str()
            .ok_or("revision `repo` must be a string")?
            .to_string();
        let commit = val
            .req_field("commit")?
            .as_str()
            .ok_or("revision `commit` must be a string")?
            .to_string();
        let art_val = val.req_field("artifact_sha256")?;
        let artifact_sha256 = if art_val.is_null() {
            None
        } else {
            Some(
                art_val
                    .as_str()
                    .ok_or("revision `artifact_sha256` must be string or null")?
                    .to_string(),
            )
        };
        Ok(Self {
            repo,
            commit,
            artifact_sha256,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObservationActionSchema {
    pub schema_id: String,
    pub visible_observations: Vec<String>,
    pub action_surface: Vec<String>,
    pub hidden_from_agent: Vec<String>,
}

impl ObservationActionSchema {
    pub fn to_json(&self) -> JsonValue {
        let str_arr =
            |xs: &[String]| JsonValue::Array(xs.iter().cloned().map(JsonValue::String).collect());
        let mut map = BTreeMap::new();
        map.insert(
            "schema_id".into(),
            JsonValue::String(self.schema_id.clone()),
        );
        map.insert(
            "visible_observations".into(),
            str_arr(&self.visible_observations),
        );
        map.insert("action_surface".into(), str_arr(&self.action_surface));
        map.insert("hidden_from_agent".into(), str_arr(&self.hidden_from_agent));
        JsonValue::Object(map)
    }

    pub fn from_json(val: &JsonValue) -> Result<Self, String> {
        let read_strs = |k: &str| -> Result<Vec<String>, String> {
            let arr = val
                .req_field(k)?
                .as_array()
                .ok_or_else(|| format!("field `{k}` must be an array of strings"))?;
            arr.iter()
                .map(|x| {
                    x.as_str()
                        .map(ToString::to_string)
                        .ok_or_else(|| format!("element of `{k}` must be a string"))
                })
                .collect()
        };
        Ok(Self {
            schema_id: val
                .req_field("schema_id")?
                .as_str()
                .ok_or("`schema_id` must be a string")?
                .to_string(),
            visible_observations: read_strs("visible_observations")?,
            action_surface: read_strs("action_surface")?,
            hidden_from_agent: read_strs("hidden_from_agent")?,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AcceptanceContract {
    pub contract_id: String,
    pub version: u32,
    pub predicate: String,
    pub trust_boundary: TrustBoundary,
    pub untrusted_producer_claims: Vec<String>,
}

impl AcceptanceContract {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "contract_id".into(),
            JsonValue::String(self.contract_id.clone()),
        );
        map.insert("version".into(), JsonValue::Uint(self.version as u64));
        map.insert(
            "predicate".into(),
            JsonValue::String(self.predicate.clone()),
        );
        map.insert(
            "trust_boundary".into(),
            JsonValue::String(self.trust_boundary.as_str().into()),
        );
        map.insert(
            "untrusted_producer_claims".into(),
            JsonValue::Array(
                self.untrusted_producer_claims
                    .iter()
                    .cloned()
                    .map(JsonValue::String)
                    .collect(),
            ),
        );
        JsonValue::Object(map)
    }

    pub fn from_json(val: &JsonValue) -> Result<Self, String> {
        let version = u32::try_from(
            val.req_field("version")?
                .as_u64()
                .ok_or("`version` must be a u32")?,
        )
        .map_err(|_| "`version` overflows u32".to_string())?;
        let claims = val
            .req_field("untrusted_producer_claims")?
            .as_array()
            .ok_or("`untrusted_producer_claims` must be an array")?
            .iter()
            .map(|x| {
                x.as_str()
                    .map(ToString::to_string)
                    .ok_or_else(|| "claim entry must be string".to_string())
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            contract_id: val
                .req_field("contract_id")?
                .as_str()
                .ok_or("`contract_id` must be a string")?
                .to_string(),
            version,
            predicate: val
                .req_field("predicate")?
                .as_str()
                .ok_or("`predicate` must be a string")?
                .to_string(),
            trust_boundary: TrustBoundary::parse(
                val.req_field("trust_boundary")?
                    .as_str()
                    .ok_or("`trust_boundary` must be a string")?,
            )?,
            untrusted_producer_claims: claims,
        })
    }
}

/// Versioned top-level receipt binding task, environment, checker, revisions,
/// limits, candidate identity, outcome taxonomy, and input/output digests.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvaluationReceipt {
    pub schema_version: String,
    pub task_id: String,
    pub environment_id: String,
    pub checker_id: String,
    pub task_generation: u32,
    pub attempt_id: String,
    pub candidate_id: String,
    pub input_sha256: String,
    pub producer_revision: RevisionPin,
    pub consumer_revision: RevisionPin,
    pub observation_action_schema: ObservationActionSchema,
    pub effective_limits: EffectiveLimits,
    pub acceptance_contract: AcceptanceContract,
    pub outcome_counts: OutcomeCounts,
}

impl EvaluationReceipt {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "schema_version".into(),
            JsonValue::String(self.schema_version.clone()),
        );
        map.insert("task_id".into(), JsonValue::String(self.task_id.clone()));
        map.insert(
            "environment_id".into(),
            JsonValue::String(self.environment_id.clone()),
        );
        map.insert(
            "checker_id".into(),
            JsonValue::String(self.checker_id.clone()),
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
            "candidate_id".into(),
            JsonValue::String(self.candidate_id.clone()),
        );
        map.insert(
            "input_sha256".into(),
            JsonValue::String(self.input_sha256.clone()),
        );
        map.insert("producer_revision".into(), self.producer_revision.to_json());
        map.insert("consumer_revision".into(), self.consumer_revision.to_json());
        map.insert(
            "observation_action_schema".into(),
            self.observation_action_schema.to_json(),
        );
        map.insert("effective_limits".into(), self.effective_limits.to_json());
        map.insert(
            "acceptance_contract".into(),
            self.acceptance_contract.to_json(),
        );
        map.insert("outcome_counts".into(), self.outcome_counts.to_json());
        JsonValue::Object(map)
    }

    pub fn canonical_sha256(&self) -> String {
        sha256_hex(to_canonical_string(&self.to_json()).as_bytes())
    }

    pub fn from_json(val: &JsonValue) -> Result<Self, String> {
        let req_str = |k: &str| -> Result<String, String> {
            val.req_field(k)?
                .as_str()
                .map(ToString::to_string)
                .ok_or_else(|| format!("receipt field `{k}` must be a string"))
        };
        let schema_version = req_str("schema_version")?;
        if schema_version != RECEIPT_SCHEMA_VERSION {
            return Err(format!(
                "unsupported receipt schema_version `{schema_version}` (expected `{RECEIPT_SCHEMA_VERSION}`)"
            ));
        }
        let task_generation = u32::try_from(
            val.req_field("task_generation")?
                .as_u64()
                .ok_or("`task_generation` must be a positive u32")?,
        )
        .map_err(|_| "`task_generation` overflows u32".to_string())?;
        if task_generation == 0 {
            return Err("`task_generation` must be positive".into());
        }
        Ok(Self {
            schema_version,
            task_id: req_str("task_id")?,
            environment_id: req_str("environment_id")?,
            checker_id: req_str("checker_id")?,
            task_generation,
            attempt_id: req_str("attempt_id")?,
            candidate_id: req_str("candidate_id")?,
            input_sha256: req_str("input_sha256")?,
            producer_revision: RevisionPin::from_json(val.req_field("producer_revision")?)?,
            consumer_revision: RevisionPin::from_json(val.req_field("consumer_revision")?)?,
            observation_action_schema: ObservationActionSchema::from_json(
                val.req_field("observation_action_schema")?,
            )?,
            effective_limits: EffectiveLimits::from_json(val.req_field("effective_limits")?)?,
            acceptance_contract: AcceptanceContract::from_json(
                val.req_field("acceptance_contract")?,
            )?,
            outcome_counts: OutcomeCounts::from_json(val.req_field("outcome_counts")?)?,
        })
    }

    pub fn from_json_str(raw: &str, limits: ParseLimits) -> Result<Self, String> {
        let val = parse_bounded(raw, limits).map_err(|e| e.to_string())?;
        Self::from_json(&val)
    }
}

/// Build a versioned `#1` receipt for the existing `route-contracts-v1` seed arm,
/// mapping route verdicts cleanly into the 8-state disjoint outcome taxonomy.
pub fn route_arm_receipt(suite: &Suite, arm: &ArmResult, attempt_id: &str) -> EvaluationReceipt {
    let mut counts = OutcomeCounts::new(arm.planned);
    for row in &arm.rows {
        let kind = match row.assessment.verdict {
            Verdict::Accepted => OutcomeKind::Accepted,
            Verdict::NoCandidate => OutcomeKind::Failed,
            Verdict::WrongTask
            | Verdict::WrongGeneration
            | Verdict::EmptyPath
            | Verdict::UnknownNode => OutcomeKind::Invalid,
            Verdict::ActionLimit
            | Verdict::WrongStart
            | Verdict::InvalidEdge
            | Verdict::WrongGoal
            | Verdict::CostLimit => OutcomeKind::Rejected,
        };
        counts.record(kind);
    }
    let suite_fingerprint = format!(
        "suite:{}:tasks:{}:ids:{}",
        suite.id,
        suite.tasks.len(),
        suite
            .tasks
            .iter()
            .map(|t| format!("{}:g{}", t.id, t.generation))
            .collect::<Vec<_>>()
            .join(",")
    );
    EvaluationReceipt {
        schema_version: RECEIPT_SCHEMA_VERSION.into(),
        task_id: suite.id.clone(),
        environment_id: "route-graph-pure-v1".into(),
        checker_id: "route-contract-v1".into(),
        task_generation: 1,
        attempt_id: attempt_id.into(),
        candidate_id: arm.policy.name().into(),
        input_sha256: sha256_hex(suite_fingerprint.as_bytes()),
        producer_revision: RevisionPin {
            repo: ENVLAB_REPO.into(),
            commit: format!("pkg-v{}", env!("CARGO_PKG_VERSION")),
            artifact_sha256: None,
        },
        consumer_revision: RevisionPin {
            repo: ENVLAB_REPO.into(),
            commit: format!("pkg-v{}", env!("CARGO_PKG_VERSION")),
            artifact_sha256: None,
        },
        observation_action_schema: ObservationActionSchema {
            schema_id: "route-graph-obs-act.v1".into(),
            visible_observations: vec![
                "node_count".into(),
                "start".into(),
                "goal".into(),
                "directed_edges_with_costs".into(),
                "max_actions".into(),
                "cost_budget".into(),
            ],
            action_surface: vec!["node_sequence_path".into()],
            hidden_from_agent: vec![],
        },
        effective_limits: EffectiveLimits {
            timeout_ms: 0,
            budget: 16_000,
            max_events: 64,
            max_depth: 16,
            max_payload_bytes: 65_536,
        },
        acceptance_contract: AcceptanceContract {
            contract_id: "route-feasibility-v1".into(),
            version: 1,
            predicate: "task/generation match, valid directed edges from start to goal, actions <= max_actions, total cost <= cost_budget".into(),
            trust_boundary: TrustBoundary::PureSameProcess,
            untrusted_producer_claims: vec!["candidate.claimed_success".into()],
        },
        outcome_counts: counts,
    }
}

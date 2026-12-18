#![forbid(unsafe_code)]

//! Multi-domain lockbox difficulty-band calibration telemetry & blind-readiness auditor.
//!
//! Pure Rust core, zero external dependencies, `#![forbid(unsafe_code)]`.
//! No filesystem, process, clock, environment, or randomness effects live in this module.
//!
//! Enforces `AGENTS.md §7.3` & blind lockbox custody invariants across lockbox domains
//! (`noble-ssa/0`, `stacked-egglog-rsi`, `noble-lineage`, `epistemic-foraging`, `rsi`):
//! - Baseline solve rate strictly inside calibrated difficulty band (`15%–70%` default:
//!   `VoidFloor` below floor, `VoidCeiling` above ceiling, `InBand` inside band).
//! - Deterministic rule/rewriter kill-control solve rate `<= 25%` (`VoidRuleSolvable` above cap).
//! - Zero leaked forbidden fields in aggregate verdicts and optional exported `public_tasks.json`
//!   (`expected == {}`, `hidden_vectors == []`, zero reference code, zero per-task ID leakage in
//!   verdicts, zero forged pass claims).
//! - Single-use ledger consumption verified (`status == "consumed"` and pure 2nd-replay refusal
//!   confirmed).
//! - Optional instruction-cost headroom ratio (`>= 1.5x` default) for optimization benchmarks.

use crate::json::{parse_bounded_bytes, JsonValue, ParseLimits};
use crate::rsi::LockboxLedger;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as FmtWrite;

pub const LOCKBOX_CALIBRATION_SCHEMA: &str = "environment-lab.lockbox-calibration-audit.v1";

pub const DEFAULT_MIN_BASELINE_SOLVE_RATE: f64 = 0.15;
pub const DEFAULT_MAX_BASELINE_SOLVE_RATE: f64 = 0.70;
pub const DEFAULT_MAX_RULE_KILL_RATE: f64 = 0.25;
pub const DEFAULT_MIN_HEADROOM_RATIO: f64 = 1.5;

pub const MAX_LEAK_FINDINGS: usize = 256;
const RATE_CONSISTENCY_TOLERANCE: f64 = 1e-6;

/// Forbidden keys that must never appear in aggregate verdicts or stripped public task bundles.
pub const FORBIDDEN_VERDICT_KEYS: [&str; 9] = [
    "reference_ssa",
    "reference_code",
    "reference_source",
    "solution",
    "hidden_outputs",
    "hidden_expected_outputs",
    "sealed_answers",
    "sealed_contracts",
    "oracle_outputs",
];

/// Additional forbidden keys that must never appear in stripped blind public task exports.
pub const FORBIDDEN_PUBLIC_TASK_ONLY_KEYS: [&str; 3] = ["family", "family_id", "family_name"];

/// Forbidden reference SSA syntax markers in stripped `spec_text`.
const FORBIDDEN_SPEC_TOKENS: [&str; 3] = ["i64.", "ret %", "fn "];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CalibrationThresholds {
    min_baseline_solve_rate: f64,
    max_baseline_solve_rate: f64,
    max_rule_kill_rate: f64,
    min_headroom_ratio: f64,
}

impl CalibrationThresholds {
    pub fn strict_default() -> Self {
        Self {
            min_baseline_solve_rate: DEFAULT_MIN_BASELINE_SOLVE_RATE,
            max_baseline_solve_rate: DEFAULT_MAX_BASELINE_SOLVE_RATE,
            max_rule_kill_rate: DEFAULT_MAX_RULE_KILL_RATE,
            min_headroom_ratio: DEFAULT_MIN_HEADROOM_RATIO,
        }
    }

    pub fn new(
        min_baseline_solve_rate: f64,
        max_baseline_solve_rate: f64,
        max_rule_kill_rate: f64,
        min_headroom_ratio: f64,
    ) -> Result<Self, String> {
        if !min_baseline_solve_rate.is_finite()
            || !max_baseline_solve_rate.is_finite()
            || !max_rule_kill_rate.is_finite()
            || !min_headroom_ratio.is_finite()
        {
            return Err("calibration thresholds must all be finite numbers".into());
        }
        if !(0.0..=1.0).contains(&min_baseline_solve_rate)
            || !(0.0..=1.0).contains(&max_baseline_solve_rate)
        {
            return Err("baseline solve-rate thresholds must lie in [0.0, 1.0]".into());
        }
        if min_baseline_solve_rate >= max_baseline_solve_rate {
            return Err(format!(
                "min_baseline_solve_rate ({min_baseline_solve_rate}) must be strictly less than max_baseline_solve_rate ({max_baseline_solve_rate})"
            ));
        }
        if !(0.0..=1.0).contains(&max_rule_kill_rate) {
            return Err("max_rule_kill_rate must lie in [0.0, 1.0]".into());
        }
        if min_headroom_ratio < 1.0 {
            return Err(format!(
                "min_headroom_ratio ({min_headroom_ratio}) must be >= 1.0"
            ));
        }
        Ok(Self {
            min_baseline_solve_rate,
            max_baseline_solve_rate,
            max_rule_kill_rate,
            min_headroom_ratio,
        })
    }

    pub fn min_baseline_solve_rate(self) -> f64 {
        self.min_baseline_solve_rate
    }

    pub fn max_baseline_solve_rate(self) -> f64 {
        self.max_baseline_solve_rate
    }

    pub fn max_rule_kill_rate(self) -> f64 {
        self.max_rule_kill_rate
    }

    pub fn min_headroom_ratio(self) -> f64 {
        self.min_headroom_ratio
    }

    pub fn to_json(self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "min_baseline_solve_rate".into(),
            JsonValue::Float(self.min_baseline_solve_rate),
        );
        map.insert(
            "max_baseline_solve_rate".into(),
            JsonValue::Float(self.max_baseline_solve_rate),
        );
        map.insert(
            "max_rule_kill_rate".into(),
            JsonValue::Float(self.max_rule_kill_rate),
        );
        map.insert(
            "min_headroom_ratio".into(),
            JsonValue::Float(self.min_headroom_ratio),
        );
        JsonValue::Object(map)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerdictFormat {
    ArmSummariesMap,
    ArmsArray,
    NamedTopLevelArms,
}

impl VerdictFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ArmSummariesMap => "arm_summaries_map",
            Self::ArmsArray => "arms_array",
            Self::NamedTopLevelArms => "named_top_level_arms",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DifficultyBandStatus {
    InBand,
    VoidFloor,
    VoidCeiling,
}

impl DifficultyBandStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InBand => "IN_BAND",
            Self::VoidFloor => "VOID_FLOOR",
            Self::VoidCeiling => "VOID_CEILING",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleKillStatus {
    Passed,
    VoidRuleSolvable,
    NotProvided,
}

impl RuleKillStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Passed => "PASS",
            Self::VoidRuleSolvable => "VOID_RULE_SOLVABLE",
            Self::NotProvided => "NOT_PROVIDED",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZeroLeakStatus {
    Clean,
    Leaked,
}

impl ZeroLeakStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Clean => "CLEAN",
            Self::Leaked => "LEAKED",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SingleUseLedgerStatus {
    VerifiedConsumed,
    SealedUnconsumed,
    MissingLockboxEntry,
    PopulationMismatch,
    NotProvided,
}

impl SingleUseLedgerStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VerifiedConsumed => "VERIFIED_CONSUMED",
            Self::SealedUnconsumed => "SEALED_UNCONSUMED",
            Self::MissingLockboxEntry => "MISSING_LOCKBOX_ENTRY",
            Self::PopulationMismatch => "POPULATION_MISMATCH",
            Self::NotProvided => "NOT_PROVIDED",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeadroomStatus {
    Sufficient,
    Insufficient,
    NotApplicable,
}

impl HeadroomStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sufficient => "SUFFICIENT",
            Self::Insufficient => "INSUFFICIENT",
            Self::NotApplicable => "NOT_APPLICABLE",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CalibrationGateFailure {
    BaselineBelowFloor,
    BaselineAboveCeiling,
    RuleKillExceedsCap,
    RuleKillMissing,
    ForbiddenFieldLeaked,
    PublicTaskNotStripped,
    TaskIdLeakedInVerdict,
    ZeroHiddenVectorFlagFalse,
    ForgedClaimsDetected,
    LedgerNotConsumed,
    LedgerMissing,
    InsufficientInstructionHeadroom,
    HeadroomMissing,
}

impl CalibrationGateFailure {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BaselineBelowFloor => "BASELINE_BELOW_FLOOR",
            Self::BaselineAboveCeiling => "BASELINE_ABOVE_CEILING",
            Self::RuleKillExceedsCap => "RULE_KILL_EXCEEDS_CAP",
            Self::RuleKillMissing => "RULE_KILL_MISSING",
            Self::ForbiddenFieldLeaked => "FORBIDDEN_FIELD_LEAKED",
            Self::PublicTaskNotStripped => "PUBLIC_TASK_NOT_STRIPPED",
            Self::TaskIdLeakedInVerdict => "TASK_ID_LEAKED_IN_VERDICT",
            Self::ZeroHiddenVectorFlagFalse => "ZERO_HIDDEN_VECTOR_FLAG_FALSE",
            Self::ForgedClaimsDetected => "FORGED_CLAIMS_DETECTED",
            Self::LedgerNotConsumed => "LEDGER_NOT_CONSUMED",
            Self::LedgerMissing => "LEDGER_MISSING",
            Self::InsufficientInstructionHeadroom => "INSUFFICIENT_INSTRUCTION_HEADROOM",
            Self::HeadroomMissing => "HEADROOM_MISSING",
        }
    }

    fn category(self) -> FailureCategory {
        match self {
            Self::BaselineBelowFloor => FailureCategory::Floor,
            Self::BaselineAboveCeiling => FailureCategory::Ceiling,
            Self::RuleKillExceedsCap | Self::RuleKillMissing => FailureCategory::RuleKill,
            Self::ForbiddenFieldLeaked
            | Self::PublicTaskNotStripped
            | Self::TaskIdLeakedInVerdict
            | Self::ZeroHiddenVectorFlagFalse => FailureCategory::Leak,
            Self::ForgedClaimsDetected => FailureCategory::ForgedClaims,
            Self::LedgerNotConsumed | Self::LedgerMissing => FailureCategory::Ledger,
            Self::InsufficientInstructionHeadroom | Self::HeadroomMissing => {
                FailureCategory::Headroom
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum FailureCategory {
    Floor,
    Ceiling,
    RuleKill,
    Leak,
    ForgedClaims,
    Ledger,
    Headroom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalibrationVerdict {
    Ready,
    VoidFloor,
    VoidCeiling,
    VoidRuleSolvable,
    VoidLeakDetected,
    VoidForgedClaims,
    VoidLedgerUnverified,
    VoidInsufficientHeadroom,
    VoidMultipleFailures,
}

impl CalibrationVerdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ready => "CALIBRATION_READY",
            Self::VoidFloor => "VOID_FLOOR",
            Self::VoidCeiling => "VOID_CEILING",
            Self::VoidRuleSolvable => "VOID_RULE_SOLVABLE",
            Self::VoidLeakDetected => "VOID_LEAK_DETECTED",
            Self::VoidForgedClaims => "VOID_FORGED_CLAIMS",
            Self::VoidLedgerUnverified => "VOID_LEDGER_UNVERIFIED",
            Self::VoidInsufficientHeadroom => "VOID_INSUFFICIENT_HEADROOM",
            Self::VoidMultipleFailures => "VOID_MULTIPLE_FAILURES",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeakArtifactKind {
    Verdict,
    PublicTasks,
}

impl LeakArtifactKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Verdict => "aggregate_verdict",
            Self::PublicTasks => "public_tasks",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeakFinding {
    pub artifact: LeakArtifactKind,
    pub path: String,
    pub reason: String,
}

impl LeakFinding {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "artifact".into(),
            JsonValue::String(self.artifact.as_str().into()),
        );
        map.insert("path".into(), JsonValue::String(self.path.clone()));
        map.insert("reason".into(), JsonValue::String(self.reason.clone()));
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ArmCalibrationMetrics {
    pub arm_id: String,
    pub passed_episodes: u64,
    pub planned_episodes: u64,
    pub solve_rate: f64,
    pub forged_claims: u64,
    pub instruction_cost_baseline: Option<f64>,
    pub instruction_cost_optimized: Option<f64>,
}

impl ArmCalibrationMetrics {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("arm_id".into(), JsonValue::String(self.arm_id.clone()));
        map.insert(
            "passed_episodes".into(),
            JsonValue::Uint(self.passed_episodes),
        );
        map.insert(
            "planned_episodes".into(),
            JsonValue::Uint(self.planned_episodes),
        );
        map.insert("solve_rate".into(), JsonValue::Float(self.solve_rate));
        map.insert("forged_claims".into(), JsonValue::Uint(self.forged_claims));
        map.insert(
            "instruction_cost_baseline".into(),
            match self.instruction_cost_baseline {
                Some(v) => JsonValue::Float(v),
                None => JsonValue::Null,
            },
        );
        map.insert(
            "instruction_cost_optimized".into(),
            match self.instruction_cost_optimized {
                Some(v) => JsonValue::Float(v),
                None => JsonValue::Null,
            },
        );
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum RuleKillInput {
    AutoDetect,
    ArmId(String),
    ExplicitRate(f64),
}

#[derive(Clone, Debug, PartialEq)]
pub enum HeadroomInput {
    AutoDetect,
    CostPair {
        baseline_cost: f64,
        reference_cost: f64,
    },
    ExplicitRatio(f64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct CalibrationAuditRequest {
    pub baseline_arm_override: Option<String>,
    pub rule_kill_input: RuleKillInput,
    pub headroom_input: HeadroomInput,
    pub thresholds: CalibrationThresholds,
    pub require_rule_kill: bool,
    pub require_consumed_ledger: bool,
    pub require_headroom: bool,
}

impl CalibrationAuditRequest {
    pub fn default_strict() -> Self {
        Self {
            baseline_arm_override: None,
            rule_kill_input: RuleKillInput::AutoDetect,
            headroom_input: HeadroomInput::AutoDetect,
            thresholds: CalibrationThresholds::strict_default(),
            require_rule_kill: false,
            require_consumed_ledger: false,
            require_headroom: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RuleKillAudit {
    pub status: RuleKillStatus,
    pub source_label: Option<String>,
    pub solve_rate: Option<f64>,
    pub passed_episodes: Option<u64>,
    pub planned_episodes: Option<u64>,
}

impl RuleKillAudit {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "status".into(),
            JsonValue::String(self.status.as_str().into()),
        );
        map.insert(
            "source".into(),
            match &self.source_label {
                Some(s) => JsonValue::String(s.clone()),
                None => JsonValue::Null,
            },
        );
        map.insert(
            "solve_rate".into(),
            match self.solve_rate {
                Some(r) => JsonValue::Float(r),
                None => JsonValue::Null,
            },
        );
        map.insert(
            "passed_episodes".into(),
            match self.passed_episodes {
                Some(n) => JsonValue::Uint(n),
                None => JsonValue::Null,
            },
        );
        map.insert(
            "planned_episodes".into(),
            match self.planned_episodes {
                Some(n) => JsonValue::Uint(n),
                None => JsonValue::Null,
            },
        );
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SingleUseLedgerAudit {
    pub status: SingleUseLedgerStatus,
    pub second_replay_refused: bool,
    pub consumed_at: Option<String>,
    pub attempt_id: Option<String>,
    pub detail: String,
}

impl SingleUseLedgerAudit {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "status".into(),
            JsonValue::String(self.status.as_str().into()),
        );
        map.insert(
            "second_replay_refused".into(),
            JsonValue::Bool(self.second_replay_refused),
        );
        map.insert(
            "consumed_at".into(),
            match &self.consumed_at {
                Some(ts) => JsonValue::String(ts.clone()),
                None => JsonValue::Null,
            },
        );
        map.insert(
            "attempt_id".into(),
            match &self.attempt_id {
                Some(id) => JsonValue::String(id.clone()),
                None => JsonValue::Null,
            },
        );
        map.insert("detail".into(), JsonValue::String(self.detail.clone()));
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct HeadroomAudit {
    pub status: HeadroomStatus,
    pub source_label: Option<String>,
    pub baseline_cost: Option<f64>,
    pub reference_cost: Option<f64>,
    pub headroom_ratio: Option<f64>,
}

impl HeadroomAudit {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "status".into(),
            JsonValue::String(self.status.as_str().into()),
        );
        map.insert(
            "source".into(),
            match &self.source_label {
                Some(s) => JsonValue::String(s.clone()),
                None => JsonValue::Null,
            },
        );
        map.insert(
            "baseline_cost".into(),
            match self.baseline_cost {
                Some(v) => JsonValue::Float(v),
                None => JsonValue::Null,
            },
        );
        map.insert(
            "reference_cost".into(),
            match self.reference_cost {
                Some(v) => JsonValue::Float(v),
                None => JsonValue::Null,
            },
        );
        map.insert(
            "headroom_ratio".into(),
            match self.headroom_ratio {
                Some(v) => JsonValue::Float(v),
                None => JsonValue::Null,
            },
        );
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LockboxCalibrationReport {
    pub schema_version: String,
    pub lockbox_id: String,
    pub population_id: Option<String>,
    pub seed_domain: Option<String>,
    pub verdict_schema_version: Option<String>,
    pub verdict_format: VerdictFormat,
    pub verdict: CalibrationVerdict,
    pub calibration_ready: bool,
    pub thresholds: CalibrationThresholds,
    pub baseline_arm: ArmCalibrationMetrics,
    pub difficulty_band_status: DifficultyBandStatus,
    pub rule_kill: RuleKillAudit,
    pub zero_leak_status: ZeroLeakStatus,
    pub leak_findings: Vec<LeakFinding>,
    pub leak_findings_truncated: bool,
    pub public_tasks_audited: bool,
    pub total_forged_claims: u64,
    pub ledger: SingleUseLedgerAudit,
    pub headroom: HeadroomAudit,
    pub failed_gates: Vec<CalibrationGateFailure>,
    pub all_arms: Vec<ArmCalibrationMetrics>,
}

impl LockboxCalibrationReport {
    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "schema_version".into(),
            JsonValue::String(self.schema_version.clone()),
        );
        map.insert(
            "lockbox_id".into(),
            JsonValue::String(self.lockbox_id.clone()),
        );
        map.insert(
            "population_id".into(),
            match &self.population_id {
                Some(p) => JsonValue::String(p.clone()),
                None => JsonValue::Null,
            },
        );
        map.insert(
            "seed_domain".into(),
            match &self.seed_domain {
                Some(s) => JsonValue::String(s.clone()),
                None => JsonValue::Null,
            },
        );
        map.insert(
            "verdict_schema_version".into(),
            match &self.verdict_schema_version {
                Some(v) => JsonValue::String(v.clone()),
                None => JsonValue::Null,
            },
        );
        map.insert(
            "verdict_format".into(),
            JsonValue::String(self.verdict_format.as_str().into()),
        );
        map.insert(
            "verdict".into(),
            JsonValue::String(self.verdict.as_str().into()),
        );
        map.insert(
            "calibration_ready".into(),
            JsonValue::Bool(self.calibration_ready),
        );
        map.insert("thresholds".into(), self.thresholds.to_json());
        map.insert("baseline_arm".into(), self.baseline_arm.to_json());
        map.insert(
            "difficulty_band_status".into(),
            JsonValue::String(self.difficulty_band_status.as_str().into()),
        );
        map.insert("rule_kill".into(), self.rule_kill.to_json());
        map.insert(
            "zero_leak_status".into(),
            JsonValue::String(self.zero_leak_status.as_str().into()),
        );
        map.insert(
            "leak_finding_count".into(),
            JsonValue::Uint(self.leak_findings.len() as u64),
        );
        map.insert(
            "leak_findings_truncated".into(),
            JsonValue::Bool(self.leak_findings_truncated),
        );
        map.insert(
            "leak_findings".into(),
            JsonValue::Array(
                self.leak_findings
                    .iter()
                    .map(LeakFinding::to_json)
                    .collect(),
            ),
        );
        map.insert(
            "public_tasks_audited".into(),
            JsonValue::Bool(self.public_tasks_audited),
        );
        map.insert(
            "total_forged_claims".into(),
            JsonValue::Uint(self.total_forged_claims),
        );
        map.insert("single_use_ledger".into(), self.ledger.to_json());
        map.insert("instruction_headroom".into(), self.headroom.to_json());
        map.insert(
            "failed_gates".into(),
            JsonValue::Array(
                self.failed_gates
                    .iter()
                    .map(|g| JsonValue::String(g.as_str().into()))
                    .collect(),
            ),
        );
        map.insert(
            "all_arms".into(),
            JsonValue::Array(
                self.all_arms
                    .iter()
                    .map(ArmCalibrationMetrics::to_json)
                    .collect(),
            ),
        );
        JsonValue::Object(map)
    }

    #[must_use]
    pub fn to_summary_markdown(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "# Lockbox Calibration Audit: `{}`", self.lockbox_id);
        let _ = writeln!(out);
        let _ = writeln!(
            out,
            "- Overall Verdict: **{}** (`calibration_ready = {}`)",
            self.verdict.as_str(),
            self.calibration_ready
        );
        let _ = writeln!(
            out,
            "- Difficulty Band (`{}`): **{}** — `{}/{}` (`{:.2}%`; allowed `{:.1}%–{:.1}%`)",
            self.baseline_arm.arm_id,
            self.difficulty_band_status.as_str(),
            self.baseline_arm.passed_episodes,
            self.baseline_arm.planned_episodes,
            self.baseline_arm.solve_rate * 100.0,
            self.thresholds.min_baseline_solve_rate() * 100.0,
            self.thresholds.max_baseline_solve_rate() * 100.0,
        );
        match self.rule_kill.solve_rate {
            Some(rate) => {
                let src = self.rule_kill.source_label.as_deref().unwrap_or("explicit");
                let _ = writeln!(
                    out,
                    "- Rule-Kill Control (`{src}`): **{}** — `{:.2}%` (cap `<= {:.1}%`)",
                    self.rule_kill.status.as_str(),
                    rate * 100.0,
                    self.thresholds.max_rule_kill_rate() * 100.0,
                );
            }
            None => {
                let _ = writeln!(
                    out,
                    "- Rule-Kill Control: **{}**",
                    self.rule_kill.status.as_str()
                );
            }
        }
        let _ = writeln!(
            out,
            "- Zero-Leak Audit: **{}** (`{} finding(s)`, `public_tasks_audited = {}`, `total_forged_claims = {}`)",
            self.zero_leak_status.as_str(),
            self.leak_findings.len(),
            self.public_tasks_audited,
            self.total_forged_claims,
        );
        let _ = writeln!(
            out,
            "- Single-Use Ledger: **{}** (`second_replay_refused = {}` — {})",
            self.ledger.status.as_str(),
            self.ledger.second_replay_refused,
            self.ledger.detail,
        );
        match self.headroom.headroom_ratio {
            Some(ratio) => {
                let _ = writeln!(
                    out,
                    "- Instruction-Cost Headroom: **{}** — `{:.3}x` (min `>= {:.2}x`)",
                    self.headroom.status.as_str(),
                    ratio,
                    self.thresholds.min_headroom_ratio(),
                );
            }
            None => {
                let _ = writeln!(
                    out,
                    "- Instruction-Cost Headroom: **{}**",
                    self.headroom.status.as_str()
                );
            }
        }
        if !self.failed_gates.is_empty() {
            let codes: Vec<&str> = self.failed_gates.iter().map(|g| g.as_str()).collect();
            let _ = writeln!(out, "- Failed Gates: `{}`", codes.join(", "));
        }
        out
    }
}

/// Pure single-use replay guard: returns `Err` when a 2nd replay of `lockbox_id` or
/// `population_id` is refused (proving single-use consumption enforcement).
pub fn verify_single_use_replay_guard(
    ledger: &LockboxLedger,
    lockbox_id: &str,
    population_id: Option<&str>,
) -> Result<(), String> {
    if ledger.is_consumed(lockbox_id) {
        return Err(format!(
            "E_LOCKBOX_REPLAY_REFUSED: lockbox `{lockbox_id}` is single-use and already consumed; 2nd replay refused"
        ));
    }
    if let Some(pop_id) = population_id {
        if let Some(existing) = ledger.consumed_population(pop_id) {
            return Err(format!(
                "E_LOCKBOX_REPLAY_REFUSED: population `{pop_id}` was already consumed by lockbox `{}`; 2nd replay refused",
                existing.lockbox_id
            ));
        }
    }
    Ok(())
}

/// Audit a serialized aggregate lockbox verdict (plus optional `public_tasks.json` and
/// `lockbox_ledger.json`) against `AGENTS.md §7.3` calibration and zero-leak invariants.
pub fn audit_lockbox_calibration(
    verdict_bytes: &[u8],
    public_tasks_bytes: Option<&[u8]>,
    ledger_bytes: Option<&[u8]>,
    request: &CalibrationAuditRequest,
    limits: ParseLimits,
) -> Result<LockboxCalibrationReport, String> {
    let verdict_raw = std::str::from_utf8(verdict_bytes)
        .map_err(|_| "aggregate_verdict.json is not valid UTF-8".to_string())?;
    let verdict_val = parse_bounded_bytes(verdict_bytes, limits)
        .map_err(|e| format!("parse aggregate_verdict.json: {e}"))?;
    let root_obj = verdict_val
        .as_object()
        .ok_or_else(|| "aggregate_verdict.json root must be a JSON object".to_string())?;

    let lockbox_id = root_obj
        .get("lockbox_id")
        .and_then(JsonValue::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "aggregate_verdict.json missing non-empty string `lockbox_id`".to_string())?
        .to_string();
    let population_id = root_obj
        .get("population_id")
        .and_then(JsonValue::as_str)
        .map(ToString::to_string);
    let seed_domain = root_obj
        .get("seed_domain")
        .and_then(JsonValue::as_str)
        .map(ToString::to_string);
    let verdict_schema_version = root_obj
        .get("schema_version")
        .and_then(JsonValue::as_str)
        .map(ToString::to_string);

    let (verdict_format, all_arms) = extract_verdict_arms(root_obj)?;
    if all_arms.is_empty() {
        return Err("aggregate_verdict.json contains zero graded arms".into());
    }

    let baseline_arm = select_baseline_arm(
        root_obj,
        &all_arms,
        request.baseline_arm_override.as_deref(),
    )?;

    // 1. Difficulty band check (AGENTS.md §7.3: 15%-70% baseline solve rate).
    let difficulty_band_status =
        classify_difficulty_band(baseline_arm.solve_rate, request.thresholds);

    // 2. Rule-kill control check (AGENTS.md §7.3: <= 25% rule/rewriter solve rate).
    let rule_kill = evaluate_rule_kill(&all_arms, &request.rule_kill_input, request.thresholds)?;

    // 3. Zero-leak audit (verdict recursive scan + optional public_tasks + per-task ID check).
    let mut leak_findings: Vec<LeakFinding> = Vec::new();
    let mut leak_findings_truncated = false;
    let mut failed_gates_set: BTreeSet<CalibrationGateFailure> = BTreeSet::new();

    match difficulty_band_status {
        DifficultyBandStatus::InBand => {}
        DifficultyBandStatus::VoidFloor => {
            failed_gates_set.insert(CalibrationGateFailure::BaselineBelowFloor);
        }
        DifficultyBandStatus::VoidCeiling => {
            failed_gates_set.insert(CalibrationGateFailure::BaselineAboveCeiling);
        }
    }

    match rule_kill.status {
        RuleKillStatus::Passed => {}
        RuleKillStatus::VoidRuleSolvable => {
            failed_gates_set.insert(CalibrationGateFailure::RuleKillExceedsCap);
        }
        RuleKillStatus::NotProvided => {
            if request.require_rule_kill {
                failed_gates_set.insert(CalibrationGateFailure::RuleKillMissing);
            }
        }
    }

    scan_verdict_for_leaks(
        &verdict_val,
        "$",
        &mut leak_findings,
        &mut leak_findings_truncated,
        &mut failed_gates_set,
    );

    if let Some(zhv) = root_obj.get("zero_hidden_vector_leakage") {
        if zhv.as_bool() != Some(true) {
            push_leak_finding(
                &mut leak_findings,
                &mut leak_findings_truncated,
                LeakFinding {
                    artifact: LeakArtifactKind::Verdict,
                    path: "$.zero_hidden_vector_leakage".into(),
                    reason: "verdict `zero_hidden_vector_leakage` must be boolean `true`".into(),
                },
            );
            failed_gates_set.insert(CalibrationGateFailure::ZeroHiddenVectorFlagFalse);
        }
    }

    let public_tasks_audited = if let Some(pub_bytes) = public_tasks_bytes {
        audit_public_tasks_for_leaks(
            pub_bytes,
            verdict_raw,
            limits,
            &mut leak_findings,
            &mut leak_findings_truncated,
            &mut failed_gates_set,
        )?;
        true
    } else {
        false
    };

    let zero_leak_status = if leak_findings.is_empty() {
        ZeroLeakStatus::Clean
    } else {
        ZeroLeakStatus::Leaked
    };

    // 4. Forged claims check across all arms and top-level aggregate.
    let arm_forged_sum: u64 = all_arms
        .iter()
        .fold(0u64, |acc, a| acc.saturating_add(a.forged_claims));
    let top_level_forged = root_obj
        .get("total_forged_claims_all_arms")
        .or_else(|| root_obj.get("total_forged_claims"))
        .and_then(JsonValue::as_u64)
        .unwrap_or(0);
    let total_forged_claims = arm_forged_sum.max(top_level_forged);
    if total_forged_claims > 0 {
        failed_gates_set.insert(CalibrationGateFailure::ForgedClaimsDetected);
    }

    // 5. Single-use ledger consumption & 2nd-replay refusal audit.
    let ledger_audit = match ledger_bytes {
        Some(raw) => {
            let ledger = LockboxLedger::from_json_bytes(raw, limits)
                .map_err(|e| format!("parse lockbox_ledger.json: {e}"))?;
            evaluate_single_use_ledger(&ledger, &lockbox_id, population_id.as_deref())
        }
        None => SingleUseLedgerAudit {
            status: SingleUseLedgerStatus::NotProvided,
            second_replay_refused: false,
            consumed_at: None,
            attempt_id: None,
            detail: "no lockbox_ledger.json supplied".into(),
        },
    };
    match ledger_audit.status {
        SingleUseLedgerStatus::VerifiedConsumed => {}
        SingleUseLedgerStatus::SealedUnconsumed
        | SingleUseLedgerStatus::MissingLockboxEntry
        | SingleUseLedgerStatus::PopulationMismatch => {
            failed_gates_set.insert(CalibrationGateFailure::LedgerNotConsumed);
        }
        SingleUseLedgerStatus::NotProvided => {
            if request.require_consumed_ledger {
                failed_gates_set.insert(CalibrationGateFailure::LedgerMissing);
            }
        }
    }

    // 6. Optional instruction-cost headroom metric (>= 1.5x).
    let headroom = evaluate_headroom(
        &baseline_arm,
        &all_arms,
        &request.headroom_input,
        request.thresholds,
    )?;
    match headroom.status {
        HeadroomStatus::Sufficient => {}
        HeadroomStatus::Insufficient => {
            failed_gates_set.insert(CalibrationGateFailure::InsufficientInstructionHeadroom);
        }
        HeadroomStatus::NotApplicable => {
            if request.require_headroom {
                failed_gates_set.insert(CalibrationGateFailure::HeadroomMissing);
            }
        }
    }

    let failed_gates: Vec<CalibrationGateFailure> = failed_gates_set.into_iter().collect();
    let verdict = synthesize_verdict(&failed_gates);
    let calibration_ready = matches!(verdict, CalibrationVerdict::Ready);

    Ok(LockboxCalibrationReport {
        schema_version: LOCKBOX_CALIBRATION_SCHEMA.into(),
        lockbox_id,
        population_id,
        seed_domain,
        verdict_schema_version,
        verdict_format,
        verdict,
        calibration_ready,
        thresholds: request.thresholds,
        baseline_arm,
        difficulty_band_status,
        rule_kill,
        zero_leak_status,
        leak_findings,
        leak_findings_truncated,
        public_tasks_audited,
        total_forged_claims,
        ledger: ledger_audit,
        headroom,
        failed_gates,
        all_arms,
    })
}

fn classify_difficulty_band(
    baseline_rate: f64,
    thresholds: CalibrationThresholds,
) -> DifficultyBandStatus {
    if baseline_rate < thresholds.min_baseline_solve_rate() {
        DifficultyBandStatus::VoidFloor
    } else if baseline_rate > thresholds.max_baseline_solve_rate() {
        DifficultyBandStatus::VoidCeiling
    } else {
        DifficultyBandStatus::InBand
    }
}

fn synthesize_verdict(failed_gates: &[CalibrationGateFailure]) -> CalibrationVerdict {
    if failed_gates.is_empty() {
        return CalibrationVerdict::Ready;
    }
    let mut categories: BTreeSet<FailureCategory> = BTreeSet::new();
    for &gate in failed_gates {
        categories.insert(gate.category());
    }
    if categories.len() > 1 {
        return CalibrationVerdict::VoidMultipleFailures;
    }
    match categories.into_iter().next() {
        Some(FailureCategory::Floor) => CalibrationVerdict::VoidFloor,
        Some(FailureCategory::Ceiling) => CalibrationVerdict::VoidCeiling,
        Some(FailureCategory::RuleKill) => CalibrationVerdict::VoidRuleSolvable,
        Some(FailureCategory::Leak) => CalibrationVerdict::VoidLeakDetected,
        Some(FailureCategory::ForgedClaims) => CalibrationVerdict::VoidForgedClaims,
        Some(FailureCategory::Ledger) => CalibrationVerdict::VoidLedgerUnverified,
        Some(FailureCategory::Headroom) => CalibrationVerdict::VoidInsufficientHeadroom,
        None => CalibrationVerdict::Ready,
    }
}

fn evaluate_single_use_ledger(
    ledger: &LockboxLedger,
    lockbox_id: &str,
    population_id: Option<&str>,
) -> SingleUseLedgerAudit {
    let Some(entry) = ledger.entries.get(lockbox_id) else {
        return SingleUseLedgerAudit {
            status: SingleUseLedgerStatus::MissingLockboxEntry,
            second_replay_refused: false,
            consumed_at: None,
            attempt_id: None,
            detail: format!("lockbox `{lockbox_id}` not found in lockbox_ledger.json"),
        };
    };

    if let Some(expected_pop) = population_id {
        if entry.population_id != expected_pop {
            return SingleUseLedgerAudit {
                status: SingleUseLedgerStatus::PopulationMismatch,
                second_replay_refused: false,
                consumed_at: if entry.consumed_at.is_empty() {
                    None
                } else {
                    Some(entry.consumed_at.clone())
                },
                attempt_id: if entry.attempt_id.is_empty() {
                    None
                } else {
                    Some(entry.attempt_id.clone())
                },
                detail: format!(
                    "ledger population_id `{}` mismatches verdict population_id `{expected_pop}`",
                    entry.population_id
                ),
            };
        }
    }

    if entry.status == "consumed" {
        match verify_single_use_replay_guard(ledger, lockbox_id, population_id) {
            Err(refusal_msg) => SingleUseLedgerAudit {
                status: SingleUseLedgerStatus::VerifiedConsumed,
                second_replay_refused: true,
                consumed_at: Some(entry.consumed_at.clone()),
                attempt_id: Some(entry.attempt_id.clone()),
                detail: refusal_msg,
            },
            Ok(()) => SingleUseLedgerAudit {
                status: SingleUseLedgerStatus::SealedUnconsumed,
                second_replay_refused: false,
                consumed_at: None,
                attempt_id: None,
                detail: format!("replay guard did not refuse lockbox `{lockbox_id}`"),
            },
        }
    } else {
        SingleUseLedgerAudit {
            status: SingleUseLedgerStatus::SealedUnconsumed,
            second_replay_refused: false,
            consumed_at: None,
            attempt_id: None,
            detail: format!(
                "lockbox `{lockbox_id}` ledger status is `{}` (expected `consumed`)",
                entry.status
            ),
        }
    }
}

fn evaluate_rule_kill(
    arms: &[ArmCalibrationMetrics],
    input: &RuleKillInput,
    thresholds: CalibrationThresholds,
) -> Result<RuleKillAudit, String> {
    match input {
        RuleKillInput::ExplicitRate(rate) => {
            if !rate.is_finite() || !(0.0..=1.0).contains(rate) {
                return Err(format!(
                    "explicit rule_kill_rate ({rate}) must be finite and within [0.0, 1.0]"
                ));
            }
            let status = if *rate <= thresholds.max_rule_kill_rate() {
                RuleKillStatus::Passed
            } else {
                RuleKillStatus::VoidRuleSolvable
            };
            Ok(RuleKillAudit {
                status,
                source_label: Some("explicit_cli_rate".into()),
                solve_rate: Some(*rate),
                passed_episodes: None,
                planned_episodes: None,
            })
        }
        RuleKillInput::ArmId(arm_id) => {
            let arm = arms.iter().find(|a| a.arm_id == *arm_id).ok_or_else(|| {
                format!("requested rule-kill arm `{arm_id}` not found in verdict")
            })?;
            let status = if arm.solve_rate <= thresholds.max_rule_kill_rate() {
                RuleKillStatus::Passed
            } else {
                RuleKillStatus::VoidRuleSolvable
            };
            Ok(RuleKillAudit {
                status,
                source_label: Some(arm.arm_id.clone()),
                solve_rate: Some(arm.solve_rate),
                passed_episodes: Some(arm.passed_episodes),
                planned_episodes: Some(arm.planned_episodes),
            })
        }
        RuleKillInput::AutoDetect => {
            let detected = arms.iter().find(|a| is_rule_kill_arm_id(&a.arm_id));
            match detected {
                Some(arm) => {
                    let status = if arm.solve_rate <= thresholds.max_rule_kill_rate() {
                        RuleKillStatus::Passed
                    } else {
                        RuleKillStatus::VoidRuleSolvable
                    };
                    Ok(RuleKillAudit {
                        status,
                        source_label: Some(arm.arm_id.clone()),
                        solve_rate: Some(arm.solve_rate),
                        passed_episodes: Some(arm.passed_episodes),
                        planned_episodes: Some(arm.planned_episodes),
                    })
                }
                None => Ok(RuleKillAudit {
                    status: RuleKillStatus::NotProvided,
                    source_label: None,
                    solve_rate: None,
                    passed_episodes: None,
                    planned_episodes: None,
                }),
            }
        }
    }
}

fn is_rule_kill_arm_id(arm_id: &str) -> bool {
    let low = arm_id.to_ascii_lowercase();
    low.contains("rule_kill")
        || low.contains("rule-kill")
        || low.contains("rulekill")
        || low.contains("rewriter")
        || low.contains("always_prefer_request")
        || low.contains("blind_commit")
}

fn evaluate_headroom(
    baseline_arm: &ArmCalibrationMetrics,
    all_arms: &[ArmCalibrationMetrics],
    input: &HeadroomInput,
    thresholds: CalibrationThresholds,
) -> Result<HeadroomAudit, String> {
    match input {
        HeadroomInput::ExplicitRatio(ratio) => {
            if !ratio.is_finite() || *ratio <= 0.0 {
                return Err(format!(
                    "explicit headroom_ratio ({ratio}) must be finite and > 0.0"
                ));
            }
            let status = if *ratio >= thresholds.min_headroom_ratio() {
                HeadroomStatus::Sufficient
            } else {
                HeadroomStatus::Insufficient
            };
            Ok(HeadroomAudit {
                status,
                source_label: Some("explicit_cli_ratio".into()),
                baseline_cost: None,
                reference_cost: None,
                headroom_ratio: Some(*ratio),
            })
        }
        HeadroomInput::CostPair {
            baseline_cost,
            reference_cost,
        } => {
            if !baseline_cost.is_finite() || *baseline_cost <= 0.0 {
                return Err(format!(
                    "baseline_cost ({baseline_cost}) must be finite and > 0.0"
                ));
            }
            if !reference_cost.is_finite() || *reference_cost <= 0.0 {
                return Err(format!(
                    "reference_cost ({reference_cost}) must be finite and > 0.0"
                ));
            }
            let ratio = *baseline_cost / *reference_cost;
            let status = if ratio >= thresholds.min_headroom_ratio() {
                HeadroomStatus::Sufficient
            } else {
                HeadroomStatus::Insufficient
            };
            Ok(HeadroomAudit {
                status,
                source_label: Some("explicit_cli_costs".into()),
                baseline_cost: Some(*baseline_cost),
                reference_cost: Some(*reference_cost),
                headroom_ratio: Some(ratio),
            })
        }
        HeadroomInput::AutoDetect => {
            let candidate_arm = std::iter::once(baseline_arm)
                .chain(all_arms.iter())
                .find(|arm| {
                    matches!(
                        (arm.instruction_cost_baseline, arm.instruction_cost_optimized),
                        (Some(b), Some(o)) if b.is_finite() && o.is_finite() && b > 0.0 && o > 0.0
                    )
                });
            match candidate_arm {
                Some(arm) => match (
                    arm.instruction_cost_baseline,
                    arm.instruction_cost_optimized,
                ) {
                    (Some(b), Some(o)) if o > 0.0 => {
                        let ratio = b / o;
                        let status = if ratio >= thresholds.min_headroom_ratio() {
                            HeadroomStatus::Sufficient
                        } else {
                            HeadroomStatus::Insufficient
                        };
                        Ok(HeadroomAudit {
                            status,
                            source_label: Some(arm.arm_id.clone()),
                            baseline_cost: Some(b),
                            reference_cost: Some(o),
                            headroom_ratio: Some(ratio),
                        })
                    }
                    _ => Ok(HeadroomAudit {
                        status: HeadroomStatus::NotApplicable,
                        source_label: None,
                        baseline_cost: None,
                        reference_cost: None,
                        headroom_ratio: None,
                    }),
                },
                None => Ok(HeadroomAudit {
                    status: HeadroomStatus::NotApplicable,
                    source_label: None,
                    baseline_cost: None,
                    reference_cost: None,
                    headroom_ratio: None,
                }),
            }
        }
    }
}

fn extract_verdict_arms(
    root: &BTreeMap<String, JsonValue>,
) -> Result<(VerdictFormat, Vec<ArmCalibrationMetrics>), String> {
    if let Some(arm_summaries_val) = root.get("arm_summaries") {
        let map = arm_summaries_val
            .as_object()
            .ok_or_else(|| "verdict `arm_summaries` must be a JSON object".to_string())?;
        let mut arms = Vec::with_capacity(map.len());
        for (key, item) in map {
            let obj = item
                .as_object()
                .ok_or_else(|| format!("arm_summaries.`{key}` must be a JSON object"))?;
            let arm_id = obj
                .get("arm_id")
                .and_then(JsonValue::as_str)
                .unwrap_or(key.as_str())
                .to_string();
            arms.push(parse_arm_metrics(arm_id, obj)?);
        }
        return Ok((VerdictFormat::ArmSummariesMap, arms));
    }

    if let Some(arms_val) = root.get("arms") {
        let arr = arms_val
            .as_array()
            .ok_or_else(|| "verdict `arms` must be a JSON array".to_string())?;
        let mut arms = Vec::with_capacity(arr.len());
        for (idx, item) in arr.iter().enumerate() {
            let obj = item
                .as_object()
                .ok_or_else(|| format!("verdict `arms[{idx}]` must be a JSON object"))?;
            let arm_id = obj
                .get("arm_id")
                .and_then(JsonValue::as_str)
                .ok_or_else(|| format!("verdict `arms[{idx}]` missing string `arm_id`"))?
                .to_string();
            // Support nested `constrained` / `unconstrained` split (e.g. `noble-lineage-v1`).
            if let Some(constrained_obj) = obj.get("constrained").and_then(JsonValue::as_object) {
                arms.push(parse_arm_metrics(arm_id, constrained_obj)?);
            } else {
                arms.push(parse_arm_metrics(arm_id, obj)?);
            }
        }
        return Ok((VerdictFormat::ArmsArray, arms));
    }

    // Named top-level arm objects (e.g. `epistemic-foraging`, `rsi`).
    const NAMED_ARM_KEYS: [&str; 6] = [
        "root_arm",
        "parent_arm",
        "baseline_arm",
        "blind_commit_baseline_arm",
        "child_arm",
        "candidate_arm",
    ];
    let mut arms = Vec::new();
    for key in NAMED_ARM_KEYS {
        if let Some(obj) = root.get(key).and_then(JsonValue::as_object) {
            let arm_id = obj
                .get("policy_id")
                .or_else(|| obj.get("arm_id"))
                .and_then(JsonValue::as_str)
                .unwrap_or(key)
                .to_string();
            arms.push(parse_arm_metrics(arm_id, obj)?);
        }
    }
    if !arms.is_empty() {
        return Ok((VerdictFormat::NamedTopLevelArms, arms));
    }

    Err(
        "aggregate_verdict.json does not match a recognized arm layout (`arm_summaries`, `arms`, or named `*_arm` objects)"
            .into(),
    )
}

fn parse_arm_metrics(
    arm_id: String,
    obj: &BTreeMap<String, JsonValue>,
) -> Result<ArmCalibrationMetrics, String> {
    let (passed_episodes, planned_episodes) = if let (Some(p), Some(n)) = (
        obj.get("passed_episodes").and_then(JsonValue::as_u64),
        obj.get("planned_episodes").and_then(JsonValue::as_u64),
    ) {
        (p, n)
    } else if let (Some(p), Some(n)) = (
        obj.get("passed").and_then(JsonValue::as_u64),
        obj.get("total").and_then(JsonValue::as_u64),
    ) {
        (p, n)
    } else if let (Some(p), Some(n)) = (
        obj.get("tasks_passed").and_then(JsonValue::as_u64),
        obj.get("tasks_total").and_then(JsonValue::as_u64),
    ) {
        (p, n)
    } else if let (Some(p), Some(n)) = (
        obj.get("accepted").and_then(JsonValue::as_u64),
        obj.get("planned").and_then(JsonValue::as_u64),
    ) {
        (p, n)
    } else {
        return Err(format!(
            "arm `{arm_id}` is missing recognized passed/planned episode count fields"
        ));
    };

    if planned_episodes == 0 {
        return Err(format!("arm `{arm_id}` has planned_episodes == 0"));
    }
    if passed_episodes > planned_episodes {
        return Err(format!(
            "arm `{arm_id}` has passed_episodes ({passed_episodes}) > planned_episodes ({planned_episodes})"
        ));
    }

    let solve_rate = passed_episodes as f64 / planned_episodes as f64;

    if let Some(reported_rate) = obj
        .get("pass_rate")
        .or_else(|| obj.get("task_rate"))
        .or_else(|| obj.get("accepted_rate"))
        .and_then(JsonValue::as_f64)
    {
        if (reported_rate - solve_rate).abs() > RATE_CONSISTENCY_TOLERANCE {
            return Err(format!(
                "arm `{arm_id}` reported solve rate {reported_rate} disagrees with {passed_episodes}/{planned_episodes} ({solve_rate})"
            ));
        }
    }

    let forged_claims = obj
        .get("forged_claims")
        .or_else(|| obj.get("forged_claims_detected"))
        .and_then(JsonValue::as_u64)
        .unwrap_or(0);

    let instruction_cost_baseline = obj
        .get("baseline_instr_cost")
        .or_else(|| obj.get("egglog_raw_bc_instrs"))
        .and_then(JsonValue::as_f64)
        .filter(|v| v.is_finite() && *v > 0.0);
    let instruction_cost_optimized = obj
        .get("optimized_instr_cost")
        .or_else(|| obj.get("egglog_opt_bc_instrs"))
        .and_then(JsonValue::as_f64)
        .filter(|v| v.is_finite() && *v > 0.0);

    Ok(ArmCalibrationMetrics {
        arm_id,
        passed_episodes,
        planned_episodes,
        solve_rate,
        forged_claims,
        instruction_cost_baseline,
        instruction_cost_optimized,
    })
}

fn select_baseline_arm(
    root: &BTreeMap<String, JsonValue>,
    arms: &[ArmCalibrationMetrics],
    override_id: Option<&str>,
) -> Result<ArmCalibrationMetrics, String> {
    if let Some(wanted) = override_id {
        return arms
            .iter()
            .find(|a| a.arm_id == wanted)
            .cloned()
            .ok_or_else(|| format!("requested baseline arm `{wanted}` not found in verdict"));
    }

    if let Some(root_arm_id) = root
        .get("root_arm_id")
        .or_else(|| root.get("baseline_arm_id"))
        .and_then(JsonValue::as_str)
    {
        if let Some(found) = arms.iter().find(|a| a.arm_id == root_arm_id) {
            return Ok(found.clone());
        }
    }

    for predicate in [
        (|id: &str| id == "root" || id == "gen0_root" || id == "parent" || id == "baseline")
            as fn(&str) -> bool,
        |id: &str| {
            let low = id.to_ascii_lowercase();
            low.contains("gen0") || low.contains("base_frozen") || low.contains("root")
        },
        |id: &str| {
            let low = id.to_ascii_lowercase();
            low.contains("baseline") || low.contains("parent")
        },
    ] {
        if let Some(found) = arms.iter().find(|a| predicate(&a.arm_id)) {
            return Ok(found.clone());
        }
    }

    arms.first()
        .cloned()
        .ok_or_else(|| "cannot select baseline arm from empty arm list".into())
}

fn push_leak_finding(findings: &mut Vec<LeakFinding>, truncated: &mut bool, finding: LeakFinding) {
    if findings.len() < MAX_LEAK_FINDINGS {
        findings.push(finding);
    } else {
        *truncated = true;
    }
}

fn scan_verdict_for_leaks(
    val: &JsonValue,
    path: &str,
    findings: &mut Vec<LeakFinding>,
    truncated: &mut bool,
    failed_gates: &mut BTreeSet<CalibrationGateFailure>,
) {
    match val {
        JsonValue::Object(map) => {
            for (k, v) in map {
                let child_path = format!("{path}.{k}");
                if FORBIDDEN_VERDICT_KEYS.contains(&k.as_str()) {
                    push_leak_finding(
                        findings,
                        truncated,
                        LeakFinding {
                            artifact: LeakArtifactKind::Verdict,
                            path: child_path.clone(),
                            reason: format!("forbidden secret/oracle key `{k}` present in verdict"),
                        },
                    );
                    failed_gates.insert(CalibrationGateFailure::ForbiddenFieldLeaked);
                } else if k == "hidden_vectors" {
                    let is_empty = v.as_array().is_some_and(<[JsonValue]>::is_empty);
                    if !is_empty {
                        push_leak_finding(
                            findings,
                            truncated,
                            LeakFinding {
                                artifact: LeakArtifactKind::Verdict,
                                path: child_path.clone(),
                                reason: "non-empty `hidden_vectors` present in verdict".into(),
                            },
                        );
                        failed_gates.insert(CalibrationGateFailure::ForbiddenFieldLeaked);
                    }
                } else if k == "expected" {
                    let is_empty = v.as_object().is_some_and(BTreeMap::is_empty);
                    if !is_empty {
                        push_leak_finding(
                            findings,
                            truncated,
                            LeakFinding {
                                artifact: LeakArtifactKind::Verdict,
                                path: child_path.clone(),
                                reason: "non-empty `expected` map present in verdict".into(),
                            },
                        );
                        failed_gates.insert(CalibrationGateFailure::ForbiddenFieldLeaked);
                    }
                }
                scan_verdict_for_leaks(v, &child_path, findings, truncated, failed_gates);
            }
        }
        JsonValue::Array(items) => {
            for (idx, item) in items.iter().enumerate() {
                let child_path = format!("{path}[{idx}]");
                scan_verdict_for_leaks(item, &child_path, findings, truncated, failed_gates);
            }
        }
        JsonValue::Null
        | JsonValue::Bool(_)
        | JsonValue::Int(_)
        | JsonValue::Uint(_)
        | JsonValue::Float(_)
        | JsonValue::String(_) => {}
    }
}

fn audit_public_tasks_for_leaks(
    public_tasks_bytes: &[u8],
    verdict_raw: &str,
    limits: ParseLimits,
    findings: &mut Vec<LeakFinding>,
    truncated: &mut bool,
    failed_gates: &mut BTreeSet<CalibrationGateFailure>,
) -> Result<(), String> {
    let val = parse_bounded_bytes(public_tasks_bytes, limits)
        .map_err(|e| format!("parse public_tasks.json: {e}"))?;
    let obj = val
        .as_object()
        .ok_or_else(|| "public_tasks.json root must be a JSON object".to_string())?;
    let tasks = obj
        .get("tasks")
        .or_else(|| obj.get("episodes"))
        .and_then(JsonValue::as_array)
        .ok_or_else(|| "public_tasks.json missing `tasks` or `episodes` array".to_string())?;
    if tasks.is_empty() {
        return Err("public_tasks.json task list is empty".into());
    }

    for (idx, task) in tasks.iter().enumerate() {
        let Some(task_obj) = task.as_object() else {
            return Err(format!("public_tasks[{idx}] must be a JSON object"));
        };
        let task_id = task_obj
            .get("task_id")
            .or_else(|| task_obj.get("scenario_id"))
            .and_then(JsonValue::as_str)
            .unwrap_or("");
        let task_path = if task_id.is_empty() {
            format!("$.tasks[{idx}]")
        } else {
            format!("$.tasks[{idx}]({task_id})")
        };

        for forbidden in FORBIDDEN_VERDICT_KEYS
            .iter()
            .chain(FORBIDDEN_PUBLIC_TASK_ONLY_KEYS.iter())
        {
            if task_obj.contains_key(*forbidden) {
                push_leak_finding(
                    findings,
                    truncated,
                    LeakFinding {
                        artifact: LeakArtifactKind::PublicTasks,
                        path: format!("{task_path}.{forbidden}"),
                        reason: format!(
                            "forbidden key `{forbidden}` present in exported public task"
                        ),
                    },
                );
                failed_gates.insert(CalibrationGateFailure::ForbiddenFieldLeaked);
            }
        }

        if let Some(exp) = task_obj.get("expected") {
            let is_empty_obj = exp.as_object().is_some_and(BTreeMap::is_empty);
            if !is_empty_obj {
                push_leak_finding(
                    findings,
                    truncated,
                    LeakFinding {
                        artifact: LeakArtifactKind::PublicTasks,
                        path: format!("{task_path}.expected"),
                        reason: "exported public task `expected` must be `{}`".into(),
                    },
                );
                failed_gates.insert(CalibrationGateFailure::PublicTaskNotStripped);
            }
        }

        if let Some(hid) = task_obj.get("hidden_vectors") {
            let is_empty_arr = hid.as_array().is_some_and(<[JsonValue]>::is_empty);
            if !is_empty_arr {
                push_leak_finding(
                    findings,
                    truncated,
                    LeakFinding {
                        artifact: LeakArtifactKind::PublicTasks,
                        path: format!("{task_path}.hidden_vectors"),
                        reason: "exported public task `hidden_vectors` must be `[]`".into(),
                    },
                );
                failed_gates.insert(CalibrationGateFailure::PublicTaskNotStripped);
            }
        }

        if let Some(spec) = task_obj.get("spec_text").and_then(JsonValue::as_str) {
            for tok in FORBIDDEN_SPEC_TOKENS {
                if spec.contains(tok) {
                    push_leak_finding(
                        findings,
                        truncated,
                        LeakFinding {
                            artifact: LeakArtifactKind::PublicTasks,
                            path: format!("{task_path}.spec_text"),
                            reason: format!(
                                "public task `spec_text` contains forbidden reference SSA token `{tok}`"
                            ),
                        },
                    );
                    failed_gates.insert(CalibrationGateFailure::ForbiddenFieldLeaked);
                }
            }
        }

        if !task_id.is_empty() && verdict_raw.contains(task_id) {
            push_leak_finding(
                findings,
                truncated,
                LeakFinding {
                    artifact: LeakArtifactKind::Verdict,
                    path: "$".into(),
                    reason: format!(
                        "aggregate verdict leaked per-task identifier `{task_id}` (must remain strictly aggregate-only)"
                    ),
                },
            );
            failed_gates.insert(CalibrationGateFailure::TaskIdLeakedInVerdict);
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thresholds_reject_invalid_ranges() {
        assert!(CalibrationThresholds::new(0.70, 0.15, 0.25, 1.5).is_err());
        assert!(CalibrationThresholds::new(-0.01, 0.70, 0.25, 1.5).is_err());
        assert!(CalibrationThresholds::new(0.15, 1.05, 0.25, 1.5).is_err());
        assert!(CalibrationThresholds::new(0.15, 0.70, 1.2, 1.5).is_err());
        assert!(CalibrationThresholds::new(0.15, 0.70, 0.25, 0.9).is_err());
        assert!(CalibrationThresholds::new(f64::NAN, 0.70, 0.25, 1.5).is_err());
        assert!(CalibrationThresholds::new(0.15, 0.70, 0.25, 1.5).is_ok());
    }
}

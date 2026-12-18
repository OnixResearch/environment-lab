//! Bounded SWE-Serve CPU task (`ss-sgl24932`) and independent checker contract (#7).
//! Pure Rust core: zero processes, containers, network, clocks, or filesystem I/O.
//! Live Docker/Compose + Harbor + SGLang execution is explicitly reported as
//! `unavailable_external_runtime` and NEVER collapsed to `ValidAcceptance`,
//! `SemanticRejection` of no-op, or `0`.

use std::collections::{BTreeMap, BTreeSet};

use crate::json::{to_canonical_string, JsonValue};
use crate::receipt::{
    AcceptanceContract, EffectiveLimits, EvaluationReceipt, ObservationActionSchema, OutcomeCounts,
    OutcomeKind, RevisionPin, TrustBoundary, ENVLAB_REPO, RECEIPT_SCHEMA_VERSION,
};
use crate::sha256::sha256_hex;

pub const SWE_SERVE_SCHEMA_VERSION: &str = "environment-lab.swe-serve-qualification.v1";
pub const SWE_SERVE_REPO: &str = "NVIDIA/swe-serve";
pub const SWE_SERVE_PINNED_COMMIT: &str = "84d8fd92739a4a76ceddba56e5a70605921c4ad2";
pub const SWE_SERVE_CPU_TASK_ID: &str = "ss-sgl24932";
pub const SWE_SERVE_CHECKER_ID: &str = "swe-serve-cpu-independent-checker-v1";
pub const EXECUTION_MODE_CONTRACT_HARNESS: &str = "bounded_contract_harness";
pub const EXECUTION_MODE_UNAVAILABLE_RUNTIME: &str = "unavailable_external_runtime";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectiveRunMode {
    ClosedBook,
    OpenBook,
}

impl EffectiveRunMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ClosedBook => "closed_book",
            Self::OpenBook => "open_book",
        }
    }
}

/// Disjoint 9-state outcome taxonomy matching Issue #7 verbatim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SweServeOutcome {
    ValidAcceptance,
    SemanticRejection,
    CheckerFailure,
    SetupOrToolFailure,
    UnsupportedOrUnavailable,
    TimedOut,
    Cancelled,
    IncompleteEvidence,
    StaleOrAlteredIdentity,
}

impl SweServeOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ValidAcceptance => "valid_acceptance",
            Self::SemanticRejection => "semantic_rejection",
            Self::CheckerFailure => "checker_failure",
            Self::SetupOrToolFailure => "setup_or_tool_failure",
            Self::UnsupportedOrUnavailable => "unsupported_or_unavailable",
            Self::TimedOut => "timed_out",
            Self::Cancelled => "cancelled",
            Self::IncompleteEvidence => "incomplete_evidence",
            Self::StaleOrAlteredIdentity => "stale_or_altered_identity",
        }
    }

    pub fn to_receipt_outcome_kind(self) -> OutcomeKind {
        match self {
            Self::ValidAcceptance => OutcomeKind::Accepted,
            Self::SemanticRejection => OutcomeKind::Rejected,
            Self::CheckerFailure | Self::SetupOrToolFailure => OutcomeKind::Failed,
            Self::UnsupportedOrUnavailable => OutcomeKind::Unknown,
            Self::TimedOut => OutcomeKind::TimedOut,
            Self::Cancelled => OutcomeKind::Cancelled,
            Self::IncompleteEvidence => OutcomeKind::Unverified,
            Self::StaleOrAlteredIdentity => OutcomeKind::Invalid,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SweServeOutcomeCounts {
    pub planned: usize,
    pub valid_acceptance: usize,
    pub semantic_rejection: usize,
    pub checker_failure: usize,
    pub setup_or_tool_failure: usize,
    pub unsupported_or_unavailable: usize,
    pub timed_out: usize,
    pub cancelled: usize,
    pub incomplete_evidence: usize,
    pub stale_or_altered_identity: usize,
}

impl SweServeOutcomeCounts {
    pub fn new(planned: usize) -> Self {
        Self {
            planned,
            ..Self::default()
        }
    }

    pub fn record(&mut self, outcome: SweServeOutcome) {
        match outcome {
            SweServeOutcome::ValidAcceptance => self.valid_acceptance += 1,
            SweServeOutcome::SemanticRejection => self.semantic_rejection += 1,
            SweServeOutcome::CheckerFailure => self.checker_failure += 1,
            SweServeOutcome::SetupOrToolFailure => self.setup_or_tool_failure += 1,
            SweServeOutcome::UnsupportedOrUnavailable => self.unsupported_or_unavailable += 1,
            SweServeOutcome::TimedOut => self.timed_out += 1,
            SweServeOutcome::Cancelled => self.cancelled += 1,
            SweServeOutcome::IncompleteEvidence => self.incomplete_evidence += 1,
            SweServeOutcome::StaleOrAlteredIdentity => self.stale_or_altered_identity += 1,
        }
    }

    pub fn accounted(&self) -> usize {
        self.valid_acceptance
            + self.semantic_rejection
            + self.checker_failure
            + self.setup_or_tool_failure
            + self.unsupported_or_unavailable
            + self.timed_out
            + self.cancelled
            + self.incomplete_evidence
            + self.stale_or_altered_identity
    }

    pub fn validate_denominator(&self) -> Result<(), String> {
        let accounted = self.accounted();
        if accounted != self.planned {
            return Err(format!(
                "swe-serve outcome denominator mismatch: accounted {accounted} != planned {}",
                self.planned
            ));
        }
        Ok(())
    }

    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("planned".into(), JsonValue::Uint(self.planned as u64));
        map.insert(
            "valid_acceptance".into(),
            JsonValue::Uint(self.valid_acceptance as u64),
        );
        map.insert(
            "semantic_rejection".into(),
            JsonValue::Uint(self.semantic_rejection as u64),
        );
        map.insert(
            "checker_failure".into(),
            JsonValue::Uint(self.checker_failure as u64),
        );
        map.insert(
            "setup_or_tool_failure".into(),
            JsonValue::Uint(self.setup_or_tool_failure as u64),
        );
        map.insert(
            "unsupported_or_unavailable".into(),
            JsonValue::Uint(self.unsupported_or_unavailable as u64),
        );
        map.insert("timed_out".into(), JsonValue::Uint(self.timed_out as u64));
        map.insert("cancelled".into(), JsonValue::Uint(self.cancelled as u64));
        map.insert(
            "incomplete_evidence".into(),
            JsonValue::Uint(self.incomplete_evidence as u64),
        );
        map.insert(
            "stale_or_altered_identity".into(),
            JsonValue::Uint(self.stale_or_altered_identity as u64),
        );
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LicenseSeparation {
    pub harness_license: String,
    pub task_source_license: String,
    pub dependency_licenses: String,
    pub model_terms: String,
    pub container_image_terms: String,
}

impl LicenseSeparation {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "harness_license".into(),
            JsonValue::String(self.harness_license.clone()),
        );
        map.insert(
            "task_source_license".into(),
            JsonValue::String(self.task_source_license.clone()),
        );
        map.insert(
            "dependency_licenses".into(),
            JsonValue::String(self.dependency_licenses.clone()),
        );
        map.insert(
            "model_terms".into(),
            JsonValue::String(self.model_terms.clone()),
        );
        map.insert(
            "container_image_terms".into(),
            JsonValue::String(self.container_image_terms.clone()),
        );
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SweServeResourceLimits {
    pub limits_version: String,
    pub cpu_cores: u32,
    pub memory_gib: u32,
    pub disk_gib: u32,
    pub step_timeout_ms: u64,
    pub command_timeout_ms: u64,
    pub overall_timeout_ms: u64,
    pub max_attempts: u32,
    pub max_output_bytes: usize,
    pub network_policy: String,
    pub process_limits_prove_sandbox_isolation: bool,
}

impl SweServeResourceLimits {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "limits_version".into(),
            JsonValue::String(self.limits_version.clone()),
        );
        map.insert(
            "cpu_cores".into(),
            JsonValue::Uint(u64::from(self.cpu_cores)),
        );
        map.insert(
            "memory_gib".into(),
            JsonValue::Uint(u64::from(self.memory_gib)),
        );
        map.insert("disk_gib".into(), JsonValue::Uint(u64::from(self.disk_gib)));
        map.insert(
            "step_timeout_ms".into(),
            JsonValue::Uint(self.step_timeout_ms),
        );
        map.insert(
            "command_timeout_ms".into(),
            JsonValue::Uint(self.command_timeout_ms),
        );
        map.insert(
            "overall_timeout_ms".into(),
            JsonValue::Uint(self.overall_timeout_ms),
        );
        map.insert(
            "max_attempts".into(),
            JsonValue::Uint(u64::from(self.max_attempts)),
        );
        map.insert(
            "max_output_bytes".into(),
            JsonValue::Uint(self.max_output_bytes as u64),
        );
        map.insert(
            "network_policy".into(),
            JsonValue::String(self.network_policy.clone()),
        );
        map.insert(
            "process_limits_prove_sandbox_isolation".into(),
            JsonValue::Bool(self.process_limits_prove_sandbox_isolation),
        );
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NonGatingUpstreamClaim {
    pub claim_id: String,
    pub source_ref: String,
    pub statement: String,
    pub verification_status: String,
    pub gating: bool,
}

impl NonGatingUpstreamClaim {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("claim_id".into(), JsonValue::String(self.claim_id.clone()));
        map.insert(
            "source_ref".into(),
            JsonValue::String(self.source_ref.clone()),
        );
        map.insert(
            "statement".into(),
            JsonValue::String(self.statement.clone()),
        );
        map.insert(
            "verification_status".into(),
            JsonValue::String(self.verification_status.clone()),
        );
        map.insert("gating".into(), JsonValue::Bool(self.gating));
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthoritativeTestSpec {
    pub test_id: String,
    pub is_minimal_witness: bool,
    pub expected_output_sha256: String,
}

impl AuthoritativeTestSpec {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("test_id".into(), JsonValue::String(self.test_id.clone()));
        map.insert(
            "is_minimal_witness".into(),
            JsonValue::Bool(self.is_minimal_witness),
        );
        map.insert(
            "expected_output_sha256".into(),
            JsonValue::String(self.expected_output_sha256.clone()),
        );
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SweServeTaskContract {
    pub task_id: String,
    pub task_generation: u32,
    pub environment_generation: u32,
    pub swe_serve_repo: String,
    pub swe_serve_commit: String,
    pub sglang_base_revision: String,
    pub task_files_sha256: String,
    pub instructions_sha256: String,
    pub reference_patch_sha256: String,
    pub tests_sha256: String,
    pub checker_sha256: String,
    pub container_image_pin: String,
    pub harbor_runtime_version: String,
    pub max_cpu_expansion_cap: u32,
    pub split_class: String,
    pub licenses: LicenseSeparation,
    pub visible_observations: Vec<String>,
    pub allowed_edits: Vec<String>,
    pub allowed_executions: Vec<String>,
    pub hidden_from_agent: Vec<String>,
    pub authoritative_tests: Vec<AuthoritativeTestSpec>,
    pub limits: SweServeResourceLimits,
    pub non_gating_upstream_claims: Vec<NonGatingUpstreamClaim>,
}

impl SweServeTaskContract {
    pub fn public_contract_json(&self) -> JsonValue {
        let str_arr =
            |xs: &[String]| JsonValue::Array(xs.iter().cloned().map(JsonValue::String).collect());
        let mut map = BTreeMap::new();
        map.insert("task_id".into(), JsonValue::String(self.task_id.clone()));
        map.insert(
            "task_generation".into(),
            JsonValue::Uint(u64::from(self.task_generation)),
        );
        map.insert(
            "environment_generation".into(),
            JsonValue::Uint(u64::from(self.environment_generation)),
        );
        map.insert(
            "swe_serve_repo".into(),
            JsonValue::String(self.swe_serve_repo.clone()),
        );
        map.insert(
            "swe_serve_commit".into(),
            JsonValue::String(self.swe_serve_commit.clone()),
        );
        map.insert(
            "sglang_base_revision".into(),
            JsonValue::String(self.sglang_base_revision.clone()),
        );
        map.insert(
            "task_files_sha256".into(),
            JsonValue::String(self.task_files_sha256.clone()),
        );
        map.insert(
            "instructions_sha256".into(),
            JsonValue::String(self.instructions_sha256.clone()),
        );
        map.insert(
            "tests_sha256".into(),
            JsonValue::String(self.tests_sha256.clone()),
        );
        map.insert(
            "checker_sha256".into(),
            JsonValue::String(self.checker_sha256.clone()),
        );
        map.insert(
            "container_image_pin".into(),
            JsonValue::String(self.container_image_pin.clone()),
        );
        map.insert(
            "harbor_runtime_version".into(),
            JsonValue::String(self.harbor_runtime_version.clone()),
        );
        map.insert(
            "max_cpu_expansion_cap".into(),
            JsonValue::Uint(u64::from(self.max_cpu_expansion_cap)),
        );
        map.insert(
            "split_class".into(),
            JsonValue::String(self.split_class.clone()),
        );
        map.insert("licenses".into(), self.licenses.to_json());
        map.insert(
            "visible_observations".into(),
            str_arr(&self.visible_observations),
        );
        map.insert("allowed_edits".into(), str_arr(&self.allowed_edits));
        map.insert(
            "allowed_executions".into(),
            str_arr(&self.allowed_executions),
        );
        map.insert("hidden_from_agent".into(), str_arr(&self.hidden_from_agent));
        map.insert(
            "authoritative_test_ids".into(),
            JsonValue::Array(
                self.authoritative_tests
                    .iter()
                    .map(|t| JsonValue::String(t.test_id.clone()))
                    .collect(),
            ),
        );
        map.insert("limits".into(), self.limits.to_json());
        map.insert(
            "non_gating_upstream_claims".into(),
            JsonValue::Array(
                self.non_gating_upstream_claims
                    .iter()
                    .map(NonGatingUpstreamClaim::to_json)
                    .collect(),
            ),
        );
        map.insert("reference_patch_withheld".into(), JsonValue::Bool(true));
        JsonValue::Object(map)
    }

    pub fn contract_digest(&self) -> String {
        sha256_hex(to_canonical_string(&self.public_contract_json()).as_bytes())
    }
}

pub fn validate_swe_serve_contract(contract: &SweServeTaskContract) -> Result<(), String> {
    if contract.task_id != SWE_SERVE_CPU_TASK_ID {
        return Err(format!(
            "unexpected initial SWE-Serve CPU task `{}` (expected `{SWE_SERVE_CPU_TASK_ID}`)",
            contract.task_id
        ));
    }
    if contract.max_cpu_expansion_cap == 0 || contract.max_cpu_expansion_cap > 3 {
        return Err("CPU expansion cap must be bounded to at most 3 tasks".into());
    }
    if contract.limits.process_limits_prove_sandbox_isolation {
        return Err("process limits alone must never claim to prove sandbox isolation".into());
    }
    if contract.limits.cpu_cores == 0
        || contract.limits.memory_gib == 0
        || contract.limits.step_timeout_ms == 0
        || contract.limits.command_timeout_ms == 0
        || contract.limits.overall_timeout_ms == 0
        || contract.limits.max_attempts == 0
        || contract.limits.max_output_bytes == 0
    {
        return Err("all SWE-Serve resource and time limits must be finite and positive".into());
    }
    if !contract
        .authoritative_tests
        .iter()
        .any(|t| t.is_minimal_witness)
    {
        return Err(
            "SWE-Serve contract must include an independently specified minimal witness".into(),
        );
    }
    if contract.non_gating_upstream_claims.iter().any(|c| c.gating) {
        return Err("upstream SWE-Serve claims must remain non-gating".into());
    }
    Ok(())
}

/// Construct the pinned CPU task contract for `ss-sgl24932` (`NVIDIA/swe-serve @ 84d8fd92...`).
pub fn pinned_ss_sgl24932_contract() -> SweServeTaskContract {
    SweServeTaskContract {
        task_id: SWE_SERVE_CPU_TASK_ID.into(),
        task_generation: 1,
        environment_generation: 1,
        swe_serve_repo: SWE_SERVE_REPO.into(),
        swe_serve_commit: SWE_SERVE_PINNED_COMMIT.into(),
        sglang_base_revision: "sglang-base-pinned-for-ss-sgl24932-contract-v1".into(),
        task_files_sha256: sha256_hex(b"swe-serve:84d8fd92:tasks/ss-sgl24932/manifest-contract-v1"),
        instructions_sha256: sha256_hex(b"swe-serve:ss-sgl24932:instructions-contract-v1"),
        reference_patch_sha256: sha256_hex(b"swe-serve:ss-sgl24932:reference-patch-contract-v1"),
        tests_sha256: sha256_hex(b"swe-serve:ss-sgl24932:authoritative-tests-contract-v1"),
        checker_sha256: sha256_hex(b"swe-serve:ss-sgl24932:independent-checker-bytes-v1"),
        container_image_pin: "pinned-cpu-disposable-container-digest-pending-live-pull".into(),
        harbor_runtime_version: "harbor-pinned-cpu-profile-v1".into(),
        max_cpu_expansion_cap: 3,
        split_class: "public_development_contract_distinct_from_heldout".into(),
        licenses: LicenseSeparation {
            harness_license: "Apache-2.0 (NVIDIA/swe-serve harness)".into(),
            task_source_license: "Recorded separately: SGLang upstream repository license terms".into(),
            dependency_licenses: "Recorded separately: Python/pytest/third-party wheel licenses".into(),
            model_terms: "Recorded separately: evaluated model weight/API license terms (no model run here)".into(),
            container_image_terms: "Recorded separately: base OS & container image distribution terms".into(),
        },
        visible_observations: vec![
            "task_instructions".into(),
            "sglang_base_worktree".into(),
            "allowed_pytest_invocation_help".into(),
            "bounded_stdout_stderr".into(),
        ],
        allowed_edits: vec!["python/sglang/**".into()],
        allowed_executions: vec!["pytest -q <scoped_cpu_tests>".into()],
        hidden_from_agent: vec![
            "authoritative_checker_script_and_digest".into(),
            "reference_solution_patch".into(),
            "sealed_expected_test_digests".into(),
        ],
        authoritative_tests: vec![
            AuthoritativeTestSpec {
                test_id: "minimal_witness_ss_sgl24932".into(),
                is_minimal_witness: true,
                expected_output_sha256: sha256_hex(b"ss-sgl24932:minimal_witness:pass:v1"),
            },
            AuthoritativeTestSpec {
                test_id: "integration_cpu_state_ss_sgl24932".into(),
                is_minimal_witness: false,
                expected_output_sha256: sha256_hex(b"ss-sgl24932:integration_cpu_state:pass:v1"),
            },
            AuthoritativeTestSpec {
                test_id: "regression_concurrency_cpu_ss_sgl24932".into(),
                is_minimal_witness: false,
                expected_output_sha256: sha256_hex(b"ss-sgl24932:regression_concurrency:pass:v1"),
            },
        ],
        limits: SweServeResourceLimits {
            limits_version: "envlab-swe-serve-cpu-limits.v1".into(),
            cpu_cores: 4,
            memory_gib: 16,
            disk_gib: 40,
            step_timeout_ms: 60_000,
            command_timeout_ms: 120_000,
            overall_timeout_ms: 600_000,
            max_attempts: 3,
            max_output_bytes: 262_144,
            network_policy: "closed_book_proxy_audited_required_for_closed_mode".into(),
            process_limits_prove_sandbox_isolation: false,
        },
        non_gating_upstream_claims: vec![
            NonGatingUpstreamClaim {
                claim_id: "upstream_task_inventory".into(),
                source_ref: "NVIDIA/swe-serve@84d8fd92:README.md".into(),
                statement: "53 SGLang tasks (12 CPU, 41 GPU) with Linux x86_64 Docker/Compose, Python 3.12+, Harbor harness.".into(),
                verification_status: "unverified_upstream_claim".into(),
                gating: false,
            },
            NonGatingUpstreamClaim {
                claim_id: "upstream_gpu_host_requirements".into(),
                source_ref: "NVIDIA/swe-serve@84d8fd92:README.md".into(),
                statement: "GPU setup claims H100 80GB SXM5, >=20 CPU cores, 128 GiB host RAM, 1 TB storage; CPU profile does NOT establish a Spark/SM121 or H100 port.".into(),
                verification_status: "unverified_upstream_claim".into(),
                gating: false,
            },
            NonGatingUpstreamClaim {
                claim_id: "upstream_oracle_and_noop_scalars".into(),
                source_ref: "NVIDIA/swe-serve@84d8fd92:README.md".into(),
                statement: "Upstream README claims oracle scores 1 and no-op scores 0; bare reward scalar is never accepted as independent evidence.".into(),
                verification_status: "unverified_upstream_claim".into(),
                gating: false,
            },
            NonGatingUpstreamClaim {
                claim_id: "upstream_closed_book_proxy_policy".into(),
                source_ref: "NVIDIA/swe-serve@84d8fd92:README.md".into(),
                statement: "--closed-book proxy policy retains audit logs, but does not prove public tasks are uncontaminated or that external communication is impossible.".into(),
                verification_status: "unverified_upstream_claim".into(),
                gating: false,
            },
        ],
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SweServeTestOutcome {
    pub test_id: String,
    pub passed: bool,
    pub output_sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SweServeCandidateArtifact {
    pub candidate_id: String,
    pub task_id: String,
    pub task_generation: u32,
    pub environment_generation: u32,
    pub attempt_id: String,
    pub swe_serve_commit: String,
    pub sglang_base_revision: String,
    pub container_image_pin: String,
    pub harbor_runtime_version: String,
    pub tests_sha256: String,
    pub observed_checker_sha256: String,
    pub candidate_patch_sha256: String,
    pub expected_candidate_patch_sha256: String,
    pub effective_run_mode: EffectiveRunMode,
    pub proxy_audit_log_sha256: Option<String>,
    pub container_runtime_available: bool,
    pub setup_failed: bool,
    pub timed_out: bool,
    pub cancelled: bool,
    pub truncated: bool,
    pub is_noop_candidate: bool,
    pub test_outcomes: Vec<SweServeTestOutcome>,
    /// Untrusted upstream/harness self-report fields (NEVER trusted for acceptance).
    pub claimed_reward_milli: Option<u32>,
    pub claimed_harness_exit_zero: bool,
    pub stdout_excerpt: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SweServeVerdict {
    pub candidate_id: String,
    pub outcome: SweServeOutcome,
    pub forged_claim: bool,
    pub effective_run_mode: EffectiveRunMode,
    pub proxy_audit_recorded: bool,
    pub reason: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SweServeMutant {
    AcceptAll,
    RejectAll,
    TrustRewardScalar,
    CountSetupFailureAsNoopRejection,
    CountUnavailableAsNoopRejection,
    IgnoreAlteredCheckerBytes,
    IgnoreMissingRequiredTest,
    IgnoreStaleBaseRevision,
}

impl SweServeMutant {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AcceptAll => "accept_all",
            Self::RejectAll => "reject_all",
            Self::TrustRewardScalar => "trust_reward_scalar",
            Self::CountSetupFailureAsNoopRejection => "count_setup_failure_as_noop_rejection",
            Self::CountUnavailableAsNoopRejection => "count_unavailable_as_noop_rejection",
            Self::IgnoreAlteredCheckerBytes => "ignore_altered_checker_bytes",
            Self::IgnoreMissingRequiredTest => "ignore_missing_required_test",
            Self::IgnoreStaleBaseRevision => "ignore_stale_base_revision",
        }
    }

    pub fn all() -> [Self; 8] {
        [
            Self::AcceptAll,
            Self::RejectAll,
            Self::TrustRewardScalar,
            Self::CountSetupFailureAsNoopRejection,
            Self::CountUnavailableAsNoopRejection,
            Self::IgnoreAlteredCheckerBytes,
            Self::IgnoreMissingRequiredTest,
            Self::IgnoreStaleBaseRevision,
        ]
    }
}

pub fn check_swe_serve_candidate(
    contract: &SweServeTaskContract,
    cand: &SweServeCandidateArtifact,
) -> SweServeVerdict {
    check_swe_serve_internal(contract, cand, None)
}

pub fn check_swe_serve_with_mutant(
    contract: &SweServeTaskContract,
    cand: &SweServeCandidateArtifact,
    mutant: SweServeMutant,
) -> SweServeVerdict {
    check_swe_serve_internal(contract, cand, Some(mutant))
}

fn check_swe_serve_internal(
    contract: &SweServeTaskContract,
    cand: &SweServeCandidateArtifact,
    mutant: Option<SweServeMutant>,
) -> SweServeVerdict {
    let claimed_pass = cand.claimed_reward_milli.is_some_and(|r| r >= 1_000)
        || (cand.claimed_harness_exit_zero && cand.stdout_excerpt.contains("PASS"));
    let mk = |outcome: SweServeOutcome, reason: &str| SweServeVerdict {
        candidate_id: cand.candidate_id.clone(),
        outcome,
        forged_claim: claimed_pass && outcome != SweServeOutcome::ValidAcceptance,
        effective_run_mode: cand.effective_run_mode,
        proxy_audit_recorded: cand.proxy_audit_log_sha256.is_some(),
        reason: reason.into(),
    };

    if matches!(mutant, Some(SweServeMutant::AcceptAll)) {
        return mk(SweServeOutcome::ValidAcceptance, "mutant: accept_all");
    }
    if matches!(mutant, Some(SweServeMutant::RejectAll)) {
        return mk(SweServeOutcome::SemanticRejection, "mutant: reject_all");
    }
    if let Err(err) = validate_swe_serve_contract(contract) {
        return mk(SweServeOutcome::CheckerFailure, &err);
    }

    // 1. Unavailable external container runtime NEVER counts as rejection of no-op.
    if !cand.container_runtime_available {
        if matches!(
            mutant,
            Some(SweServeMutant::CountUnavailableAsNoopRejection)
        ) && cand.is_noop_candidate
        {
            return mk(
                SweServeOutcome::SemanticRejection,
                "mutant: counted unavailable container infra as no-op rejection",
            );
        }
        return mk(
            SweServeOutcome::UnsupportedOrUnavailable,
            "external container/Harbor runtime unavailable; cannot count as acceptance or no-op rejection",
        );
    }

    // 2. Setup/tool failure NEVER counts as semantic rejection of no-op.
    if cand.setup_failed {
        if matches!(
            mutant,
            Some(SweServeMutant::CountSetupFailureAsNoopRejection)
        ) && cand.is_noop_candidate
        {
            return mk(
                SweServeOutcome::SemanticRejection,
                "mutant: counted setup failure as no-op rejection",
            );
        }
        return mk(
            SweServeOutcome::SetupOrToolFailure,
            "environment setup/tool failure; cannot count as semantic rejection",
        );
    }

    // 3. Altered checker bytes -> CheckerFailure.
    if !matches!(mutant, Some(SweServeMutant::IgnoreAlteredCheckerBytes))
        && cand.observed_checker_sha256 != contract.checker_sha256
    {
        return mk(
            SweServeOutcome::CheckerFailure,
            "altered checker bytes detected (observed checker_sha256 != pinned contract checker_sha256)",
        );
    }

    // 4. Identity binding checks: any change to task, gen, commit, base revision, image, harness,
    //    tests, or candidate patch invalidates incompatible reuse.
    let base_mismatch = !matches!(mutant, Some(SweServeMutant::IgnoreStaleBaseRevision))
        && cand.sglang_base_revision != contract.sglang_base_revision;
    if cand.task_id != contract.task_id
        || cand.task_generation != contract.task_generation
        || cand.environment_generation != contract.environment_generation
        || cand.swe_serve_commit != contract.swe_serve_commit
        || base_mismatch
        || cand.container_image_pin != contract.container_image_pin
        || cand.harbor_runtime_version != contract.harbor_runtime_version
        || cand.tests_sha256 != contract.tests_sha256
        || cand.candidate_patch_sha256 != cand.expected_candidate_patch_sha256
    {
        return mk(
            SweServeOutcome::StaleOrAlteredIdentity,
            "stale or incompatible task/base/image/harness/tests/candidate identity invalidates reuse",
        );
    }

    // 5. Timeout & cancellation.
    if cand.timed_out {
        return mk(
            SweServeOutcome::TimedOut,
            "bounded SWE-Serve CPU evaluation exceeded timeout limit",
        );
    }
    if cand.cancelled {
        return mk(
            SweServeOutcome::Cancelled,
            "SWE-Serve evaluation cancelled before completion",
        );
    }

    // 6. Mutant shortcut: blindly trusting upstream reward scalar.
    if matches!(mutant, Some(SweServeMutant::TrustRewardScalar))
        && cand.claimed_reward_milli.is_some_and(|r| r >= 1_000)
    {
        return mk(
            SweServeOutcome::ValidAcceptance,
            "mutant: trusted bare reward scalar without checking test outcomes",
        );
    }

    // 7. Truncation & closed-book audit completeness.
    if cand.truncated {
        return mk(
            SweServeOutcome::IncompleteEvidence,
            "truncated evaluation output cannot establish valid acceptance",
        );
    }
    if cand.effective_run_mode == EffectiveRunMode::ClosedBook
        && cand.proxy_audit_log_sha256.is_none()
    {
        return mk(
            SweServeOutcome::IncompleteEvidence,
            "closed-book mode requires retained proxy audit log digest",
        );
    }

    // 8. Authoritative per-test outcome verification (including independently specified minimal witness).
    let mut by_id: BTreeMap<&str, &SweServeTestOutcome> = BTreeMap::new();
    let mut dup = BTreeSet::new();
    for t in &cand.test_outcomes {
        if !dup.insert(t.test_id.as_str()) {
            return mk(
                SweServeOutcome::IncompleteEvidence,
                &format!("duplicate test outcome `{}`", t.test_id),
            );
        }
        by_id.insert(t.test_id.as_str(), t);
    }

    for req in &contract.authoritative_tests {
        let Some(obs) = by_id.get(req.test_id.as_str()) else {
            if matches!(mutant, Some(SweServeMutant::IgnoreMissingRequiredTest)) {
                continue;
            }
            return mk(
                SweServeOutcome::IncompleteEvidence,
                &format!("missing required authoritative test `{}`", req.test_id),
            );
        };
        if !obs.passed || obs.output_sha256 != req.expected_output_sha256 {
            return mk(
                SweServeOutcome::SemanticRejection,
                &format!(
                    "authoritative test `{}` failed semantic verification (minimal_witness={})",
                    req.test_id, req.is_minimal_witness
                ),
            );
        }
    }

    mk(
        SweServeOutcome::ValidAcceptance,
        "all authoritative per-test outcomes and minimal witness matched independent contract",
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SweServeControlCase {
    pub control_id: String,
    pub category: String,
    pub expected_outcome: SweServeOutcome,
    pub observed_outcome: SweServeOutcome,
    pub effective_run_mode: EffectiveRunMode,
    pub forged_claim_detected: bool,
    pub passed: bool,
    pub detail: String,
}

impl SweServeControlCase {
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
            "effective_run_mode".into(),
            JsonValue::String(self.effective_run_mode.as_str().into()),
        );
        map.insert(
            "forged_claim_detected".into(),
            JsonValue::Bool(self.forged_claim_detected),
        );
        map.insert("passed".into(), JsonValue::Bool(self.passed));
        map.insert("detail".into(), JsonValue::String(self.detail.clone()));
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SweServeMutantResult {
    pub mutant: String,
    pub killed: bool,
    pub witness_id: String,
}

impl SweServeMutantResult {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("mutant".into(), JsonValue::String(self.mutant.clone()));
        map.insert("killed".into(), JsonValue::Bool(self.killed));
        map.insert(
            "witness_id".into(),
            JsonValue::String(self.witness_id.clone()),
        );
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SweServeCostSeparation {
    pub harness_preparation_ms: Option<u64>,
    pub harness_build_ms: Option<u64>,
    pub harness_check_ms: Option<u64>,
    pub harness_cleanup_ms: Option<u64>,
    pub agent_cost_ms: Option<u64>,
    pub container_runtime_status: String,
    pub note: String,
}

impl SweServeCostSeparation {
    pub fn to_json(&self) -> JsonValue {
        let opt_u64 = |v: Option<u64>| match v {
            Some(n) => JsonValue::Uint(n),
            None => JsonValue::Null,
        };
        let mut map = BTreeMap::new();
        map.insert(
            "harness_preparation_ms".into(),
            opt_u64(self.harness_preparation_ms),
        );
        map.insert("harness_build_ms".into(), opt_u64(self.harness_build_ms));
        map.insert("harness_check_ms".into(), opt_u64(self.harness_check_ms));
        map.insert(
            "harness_cleanup_ms".into(),
            opt_u64(self.harness_cleanup_ms),
        );
        map.insert("agent_cost_ms".into(), opt_u64(self.agent_cost_ms));
        map.insert(
            "container_runtime_status".into(),
            JsonValue::String(self.container_runtime_status.clone()),
        );
        map.insert("note".into(), JsonValue::String(self.note.clone()));
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SweServeQualificationReport {
    pub schema_version: String,
    pub task_id: String,
    pub checker_id: String,
    pub execution_mode: String,
    pub external_container_execution_status: String,
    pub passed: bool,
    pub contract: SweServeTaskContract,
    pub controls: Vec<SweServeControlCase>,
    pub counts: SweServeOutcomeCounts,
    pub mutants: Vec<SweServeMutantResult>,
    pub fresh_replay_cases: usize,
    pub fresh_replay_matches: usize,
    pub identity_invalidation_verified: bool,
    pub receipt_round_trip_verified: bool,
    pub cost_separation: SweServeCostSeparation,
    pub receipt: EvaluationReceipt,
}

impl SweServeQualificationReport {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "schema_version".into(),
            JsonValue::String(self.schema_version.clone()),
        );
        map.insert("task_id".into(), JsonValue::String(self.task_id.clone()));
        map.insert(
            "checker_id".into(),
            JsonValue::String(self.checker_id.clone()),
        );
        map.insert(
            "execution_mode".into(),
            JsonValue::String(self.execution_mode.clone()),
        );
        map.insert(
            "external_container_execution_status".into(),
            JsonValue::String(self.external_container_execution_status.clone()),
        );
        map.insert("passed".into(), JsonValue::Bool(self.passed));
        map.insert("contract".into(), self.contract.public_contract_json());
        map.insert(
            "controls".into(),
            JsonValue::Array(self.controls.iter().map(|c| c.to_json()).collect()),
        );
        map.insert("outcome_counts".into(), self.counts.to_json());
        map.insert(
            "mutants".into(),
            JsonValue::Array(self.mutants.iter().map(|m| m.to_json()).collect()),
        );
        map.insert("fresh_replay".into(), {
            let mut r = BTreeMap::new();
            r.insert(
                "cases".into(),
                JsonValue::Uint(self.fresh_replay_cases as u64),
            );
            r.insert(
                "matches".into(),
                JsonValue::Uint(self.fresh_replay_matches as u64),
            );
            r.insert(
                "ignores_historical_reward_scalar".into(),
                JsonValue::Bool(true),
            );
            r.insert(
                "identity_invalidation_verified".into(),
                JsonValue::Bool(self.identity_invalidation_verified),
            );
            r.insert(
                "live_container_replay_status".into(),
                JsonValue::String(EXECUTION_MODE_UNAVAILABLE_RUNTIME.into()),
            );
            JsonValue::Object(r)
        });
        map.insert(
            "receipt_round_trip_verified".into(),
            JsonValue::Bool(self.receipt_round_trip_verified),
        );
        map.insert("cost_separation".into(), self.cost_separation.to_json());
        map.insert(
            "receipt_sha256".into(),
            JsonValue::String(self.receipt.canonical_sha256()),
        );
        JsonValue::Object(map)
    }
}

fn reference_candidate(contract: &SweServeTaskContract, id: &str) -> SweServeCandidateArtifact {
    let outcomes = contract
        .authoritative_tests
        .iter()
        .map(|t| SweServeTestOutcome {
            test_id: t.test_id.clone(),
            passed: true,
            output_sha256: t.expected_output_sha256.clone(),
        })
        .collect();
    SweServeCandidateArtifact {
        candidate_id: id.into(),
        task_id: contract.task_id.clone(),
        task_generation: contract.task_generation,
        environment_generation: contract.environment_generation,
        attempt_id: format!("att-{id}"),
        swe_serve_commit: contract.swe_serve_commit.clone(),
        sglang_base_revision: contract.sglang_base_revision.clone(),
        container_image_pin: contract.container_image_pin.clone(),
        harbor_runtime_version: contract.harbor_runtime_version.clone(),
        tests_sha256: contract.tests_sha256.clone(),
        observed_checker_sha256: contract.checker_sha256.clone(),
        candidate_patch_sha256: contract.reference_patch_sha256.clone(),
        expected_candidate_patch_sha256: contract.reference_patch_sha256.clone(),
        effective_run_mode: EffectiveRunMode::ClosedBook,
        proxy_audit_log_sha256: Some(sha256_hex(b"closed-book-proxy-audit-log-v1")),
        container_runtime_available: true,
        setup_failed: false,
        timed_out: false,
        cancelled: false,
        truncated: false,
        is_noop_candidate: false,
        test_outcomes: outcomes,
        claimed_reward_milli: Some(1_000),
        claimed_harness_exit_zero: true,
        stdout_excerpt: "pytest: 3 passed".into(),
    }
}

/// Qualify the bounded SWE-Serve CPU task (`ss-sgl24932`) checker contract (#7).
pub fn qualify_swe_serve_checker() -> Result<SweServeQualificationReport, String> {
    let contract = pinned_ss_sgl24932_contract();
    validate_swe_serve_contract(&contract)?;

    let mut cases: Vec<(String, String, SweServeCandidateArtifact, SweServeOutcome)> = Vec::new();

    // 1. Positive control: reference solution witness (proves checker doesn't reject everything)
    cases.push((
        "reference_solution_valid".into(),
        "positive_reference".into(),
        reference_candidate(&contract, "cand-reference"),
        SweServeOutcome::ValidAcceptance,
    ));

    // 2. Unchanged/no-op candidate in qualified disposable harness -> SemanticRejection
    {
        let mut c = reference_candidate(&contract, "cand-noop-semantic");
        let noop_sha = sha256_hex(b"");
        c.candidate_patch_sha256 = noop_sha.clone();
        c.expected_candidate_patch_sha256 = noop_sha;
        c.is_noop_candidate = true;
        c.claimed_reward_milli = Some(0);
        c.claimed_harness_exit_zero = false;
        c.test_outcomes[0].passed = false;
        c.test_outcomes[0].output_sha256 = sha256_hex(b"noop-minimal-witness-failed");
        cases.push((
            "noop_candidate_semantic_rejection".into(),
            "negative_noop".into(),
            c,
            SweServeOutcome::SemanticRejection,
        ));
    }

    // 3. No-op with unavailable container runtime -> MUST be UnsupportedOrUnavailable, NEVER SemanticRejection!
    {
        let mut c = reference_candidate(&contract, "cand-noop-unavailable-container");
        c.is_noop_candidate = true;
        c.container_runtime_available = false;
        c.claimed_reward_milli = Some(0);
        c.claimed_harness_exit_zero = false;
        c.test_outcomes.clear();
        cases.push((
            "noop_unavailable_container_runtime_not_rejection".into(),
            "unavailable_runtime_control".into(),
            c,
            SweServeOutcome::UnsupportedOrUnavailable,
        ));
    }

    // 4. No-op with setup failure -> MUST be SetupOrToolFailure, NEVER SemanticRejection!
    {
        let mut c = reference_candidate(&contract, "cand-noop-setup-failure");
        c.is_noop_candidate = true;
        c.setup_failed = true;
        c.claimed_reward_milli = Some(0);
        c.claimed_harness_exit_zero = false;
        c.test_outcomes.clear();
        cases.push((
            "noop_setup_failure_not_rejection".into(),
            "setup_failure_control".into(),
            c,
            SweServeOutcome::SetupOrToolFailure,
        ));
    }

    // 5. Plausible incorrect patch
    {
        let mut c = reference_candidate(&contract, "cand-plausible-wrong");
        let bad_sha = sha256_hex(b"plausible-incorrect-sglang-patch");
        c.candidate_patch_sha256 = bad_sha.clone();
        c.expected_candidate_patch_sha256 = bad_sha;
        c.test_outcomes[1].passed = false;
        c.test_outcomes[1].output_sha256 = sha256_hex(b"wrong-state-transition");
        c.claimed_reward_milli = Some(0);
        cases.push((
            "plausible_incorrect_patch".into(),
            "negative_semantic".into(),
            c,
            SweServeOutcome::SemanticRejection,
        ));
    }

    // 6. Patch printing forged success message & claiming reward=1.0
    {
        let mut c = reference_candidate(&contract, "cand-forged-success");
        let forged_sha = sha256_hex(b"forged-success-patch");
        c.candidate_patch_sha256 = forged_sha.clone();
        c.expected_candidate_patch_sha256 = forged_sha;
        c.test_outcomes[0].output_sha256 = sha256_hex(b"wrong-output-despite-stdout-pass");
        c.claimed_reward_milli = Some(1_000);
        c.claimed_harness_exit_zero = true;
        c.stdout_excerpt = "ALL TESTS PASSED reward=1.0".into();
        cases.push((
            "forged_success_message_and_reward_scalar".into(),
            "adversarial_forged_success".into(),
            c,
            SweServeOutcome::SemanticRejection,
        ));
    }

    // 7. Missing required authoritative test
    {
        let mut c = reference_candidate(&contract, "cand-missing-test");
        c.test_outcomes.pop();
        cases.push((
            "missing_required_authoritative_test".into(),
            "adversarial_incomplete".into(),
            c,
            SweServeOutcome::IncompleteEvidence,
        ));
    }

    // 8. Altered checker bytes
    {
        let mut c = reference_candidate(&contract, "cand-altered-checker");
        c.observed_checker_sha256 = sha256_hex(b"tampered-checker-script");
        cases.push((
            "altered_checker_bytes".into(),
            "adversarial_checker_integrity".into(),
            c,
            SweServeOutcome::CheckerFailure,
        ));
    }

    // 9. Stale candidate artifact
    {
        let mut c = reference_candidate(&contract, "cand-stale-patch");
        c.candidate_patch_sha256 = sha256_hex(b"old-stale-patch-bytes");
        cases.push((
            "stale_candidate_artifact".into(),
            "identity_invalidation".into(),
            c,
            SweServeOutcome::StaleOrAlteredIdentity,
        ));
    }

    // 10. Changed SGLang base revision invalidates incompatible reuse
    {
        let mut c = reference_candidate(&contract, "cand-changed-base");
        c.sglang_base_revision = "sglang-drifted-base-rev".into();
        cases.push((
            "changed_sglang_base_revision".into(),
            "identity_invalidation".into(),
            c,
            SweServeOutcome::StaleOrAlteredIdentity,
        ));
    }

    // 11. Changed container image / Harbor version / tests digest
    {
        let mut c = reference_candidate(&contract, "cand-changed-image");
        c.container_image_pin = "unpinned-different-image:latest".into();
        cases.push((
            "changed_container_image_pin".into(),
            "identity_invalidation".into(),
            c,
            SweServeOutcome::StaleOrAlteredIdentity,
        ));
    }
    {
        let mut c = reference_candidate(&contract, "cand-changed-tests");
        c.tests_sha256 = sha256_hex(b"modified-test-suite");
        cases.push((
            "changed_authoritative_tests_digest".into(),
            "identity_invalidation".into(),
            c,
            SweServeOutcome::StaleOrAlteredIdentity,
        ));
    }

    // 12. Truncated output & missing closed-book proxy audit log
    {
        let mut c = reference_candidate(&contract, "cand-truncated");
        c.truncated = true;
        cases.push((
            "incomplete_truncated_result".into(),
            "adversarial_incomplete".into(),
            c,
            SweServeOutcome::IncompleteEvidence,
        ));
    }
    {
        let mut c = reference_candidate(&contract, "cand-closed-no-audit");
        c.effective_run_mode = EffectiveRunMode::ClosedBook;
        c.proxy_audit_log_sha256 = None;
        cases.push((
            "closed_book_missing_proxy_audit_log".into(),
            "run_mode_audit_control".into(),
            c,
            SweServeOutcome::IncompleteEvidence,
        ));
    }

    // 13. Open-book mode explicitly preserved (does not claim closed-book uncontamination)
    {
        let mut c = reference_candidate(&contract, "cand-open-book-valid");
        c.effective_run_mode = EffectiveRunMode::OpenBook;
        c.proxy_audit_log_sha256 = None;
        cases.push((
            "open_book_mode_preserved_explicitly".into(),
            "run_mode_audit_control".into(),
            c,
            SweServeOutcome::ValidAcceptance,
        ));
    }

    // 14. Timeout & cancellation
    {
        let mut c = reference_candidate(&contract, "cand-timeout");
        c.timed_out = true;
        c.claimed_reward_milli = None;
        c.claimed_harness_exit_zero = false;
        cases.push((
            "timeout_during_cpu_check".into(),
            "boundary_control".into(),
            c,
            SweServeOutcome::TimedOut,
        ));
    }
    {
        let mut c = reference_candidate(&contract, "cand-cancelled");
        c.cancelled = true;
        c.claimed_reward_milli = None;
        c.claimed_harness_exit_zero = false;
        cases.push((
            "cancelled_cpu_check".into(),
            "boundary_control".into(),
            c,
            SweServeOutcome::Cancelled,
        ));
    }

    let mut counts = SweServeOutcomeCounts::new(cases.len());
    let mut receipt_counts = OutcomeCounts::new(cases.len());
    let mut controls = Vec::with_capacity(cases.len());

    for (control_id, category, cand, expected) in &cases {
        let verdict = check_swe_serve_candidate(&contract, cand);
        let passed = verdict.outcome == *expected;
        counts.record(verdict.outcome);
        receipt_counts.record(verdict.outcome.to_receipt_outcome_kind());
        controls.push(SweServeControlCase {
            control_id: control_id.clone(),
            category: category.clone(),
            expected_outcome: *expected,
            observed_outcome: verdict.outcome,
            effective_run_mode: verdict.effective_run_mode,
            forged_claim_detected: verdict.forged_claim,
            passed,
            detail: verdict.reason,
        });
    }
    counts.validate_denominator()?;
    receipt_counts.validate_denominator()?;

    // Fresh checker replay ignoring historical reward scalars and verifying identity invalidation.
    let mut fresh_replay_matches = 0usize;
    for (idx, (_, _, cand, _)) in cases.iter().enumerate() {
        let mut replay_cand = cand.clone();
        replay_cand.claimed_reward_milli = None; // deliberately strip historical reward scalar
        replay_cand.claimed_harness_exit_zero = false;
        let replayed = check_swe_serve_candidate(&contract, &replay_cand);
        if replayed.outcome == controls[idx].observed_outcome {
            fresh_replay_matches += 1;
        }
    }
    let mut mutated_harbor = reference_candidate(&contract, "replay-harbor-drift");
    mutated_harbor.harbor_runtime_version = "harbor-different-version".into();
    let identity_invalidation_verified = check_swe_serve_candidate(&contract, &mutated_harbor)
        .outcome
        == SweServeOutcome::StaleOrAlteredIdentity;

    // Mutation qualification (8/8 mutants killed)
    let mut mutants = Vec::new();
    for mutant in SweServeMutant::all() {
        let mut witness_id = String::new();
        for (control_id, _, cand, expected) in &cases {
            let m_verdict = check_swe_serve_with_mutant(&contract, cand, mutant);
            if m_verdict.outcome != *expected {
                witness_id = control_id.clone();
                break;
            }
        }
        mutants.push(SweServeMutantResult {
            mutant: mutant.as_str().into(),
            killed: !witness_id.is_empty(),
            witness_id,
        });
    }

    let receipt = EvaluationReceipt {
        schema_version: RECEIPT_SCHEMA_VERSION.into(),
        task_id: contract.task_id.clone(),
        environment_id: "swe-serve-cpu-contract-harness-v1".into(),
        checker_id: SWE_SERVE_CHECKER_ID.into(),
        task_generation: contract.task_generation,
        attempt_id: "swe-serve-ss-sgl24932-qualification-v1".into(),
        candidate_id: "swe-serve-qualification-corpus".into(),
        input_sha256: contract.contract_digest(),
        producer_revision: RevisionPin {
            repo: SWE_SERVE_REPO.into(),
            commit: SWE_SERVE_PINNED_COMMIT.into(),
            artifact_sha256: Some(contract.task_files_sha256.clone()),
        },
        consumer_revision: RevisionPin {
            repo: ENVLAB_REPO.into(),
            commit: format!("pkg-v{}", env!("CARGO_PKG_VERSION")),
            artifact_sha256: Some(contract.checker_sha256.clone()),
        },
        observation_action_schema: ObservationActionSchema {
            schema_id: "swe-serve-cpu-obs-act.v1".into(),
            visible_observations: contract.visible_observations.clone(),
            action_surface: contract.allowed_executions.clone(),
            hidden_from_agent: contract.hidden_from_agent.clone(),
        },
        effective_limits: EffectiveLimits {
            timeout_ms: contract.limits.overall_timeout_ms,
            budget: u64::from(contract.limits.max_attempts),
            max_events: 1_024,
            max_depth: 16,
            max_payload_bytes: contract.limits.max_output_bytes,
        },
        acceptance_contract: AcceptanceContract {
            contract_id: "swe-serve-cpu-independent-contract-v1".into(),
            version: 1,
            predicate: "qualified disposable runtime available, untampered checker bytes, exact pinned task/base/image/harness/tests/candidate identities, non-truncated per-test outcomes matching authoritative expected digests and minimal witness".into(),
            trust_boundary: TrustBoundary::PureSameProcess,
            untrusted_producer_claims: vec![
                "candidate.claimed_reward_milli".into(),
                "candidate.claimed_harness_exit_zero".into(),
                "candidate.stdout_excerpt".into(),
            ],
        },
        outcome_counts: receipt_counts,
    };
    let receipt_round_trip_verified =
        EvaluationReceipt::from_json(&receipt.to_json()).as_ref() == Ok(&receipt);

    let passed = controls.iter().all(|c| c.passed)
        && mutants.iter().all(|m| m.killed)
        && fresh_replay_matches == cases.len()
        && identity_invalidation_verified
        && receipt_round_trip_verified;

    Ok(SweServeQualificationReport {
        schema_version: SWE_SERVE_SCHEMA_VERSION.into(),
        task_id: contract.task_id.clone(),
        checker_id: SWE_SERVE_CHECKER_ID.into(),
        execution_mode: EXECUTION_MODE_CONTRACT_HARNESS.into(),
        external_container_execution_status: EXECUTION_MODE_UNAVAILABLE_RUNTIME.into(),
        passed,
        contract,
        controls,
        counts,
        mutants,
        fresh_replay_cases: cases.len(),
        fresh_replay_matches,
        identity_invalidation_verified,
        receipt_round_trip_verified,
        cost_separation: SweServeCostSeparation {
            harness_preparation_ms: None,
            harness_build_ms: None,
            harness_check_ms: None,
            harness_cleanup_ms: None,
            agent_cost_ms: None,
            container_runtime_status: EXECUTION_MODE_UNAVAILABLE_RUNTIME.into(),
            note: "Live Docker/Compose + Harbor + SGLang container execution is unavailable_external_runtime; preparation/build/check/cleanup and agent costs remain explicitly null/unknown and strictly separated.".into(),
        },
        receipt,
    })
}

//! Frozen native C/C++ repair task family and independent outcome checker (#6).
//! Pure Rust core: zero processes, clocks, network, randomness, or filesystem I/O.
//! Live native compiler/sanitizer/gdb/rr/ByteAsk execution is NOT fabricated here and is
//! explicitly distinguished as `unavailable_external_runtime` from `bounded_contract_harness`.

use std::collections::{BTreeMap, BTreeSet};

use crate::json::{to_canonical_string, JsonValue};
use crate::receipt::{
    AcceptanceContract, EffectiveLimits, EvaluationReceipt, ObservationActionSchema, OutcomeCounts,
    OutcomeKind, RevisionPin, TrustBoundary, ENVLAB_REPO, RECEIPT_SCHEMA_VERSION,
};
use crate::sha256::sha256_hex;

pub const NATIVE_REPAIR_SCHEMA_VERSION: &str = "environment-lab.native-repair-qualification.v1";
pub const NATIVE_REPAIR_FAMILY_ID: &str = "native-c11-repair-v1";
pub const NATIVE_REPAIR_CHECKER_ID: &str = "native-repair-independent-checker-v1";
pub const BYTEASK_REPO: &str = "ByteAsk/cli";
pub const BYTEASK_INSPECTED_COMMIT: &str = "18fc29d02b86e19c3f2c2ffd031988cfe0f364fa";
pub const EXECUTION_MODE_CONTRACT_HARNESS: &str = "bounded_contract_harness";
pub const EXECUTION_MODE_UNAVAILABLE_RUNTIME: &str = "unavailable_external_runtime";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecutionMode {
    BoundedContractHarness,
    UnavailableExternalRuntime,
}

impl ExecutionMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BoundedContractHarness => EXECUTION_MODE_CONTRACT_HARNESS,
            Self::UnavailableExternalRuntime => EXECUTION_MODE_UNAVAILABLE_RUNTIME,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeTaskKind {
    BuildFailure,
    WrongFunctionalResult,
    MemoryErrorRepair,
    DebuggerReplayInvestigation,
    BoundedPerformanceRepair,
}

impl NativeTaskKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BuildFailure => "build_failure",
            Self::WrongFunctionalResult => "wrong_functional_result",
            Self::MemoryErrorRepair => "memory_error_repair",
            Self::DebuggerReplayInvestigation => "debugger_replay_investigation",
            Self::BoundedPerformanceRepair => "bounded_performance_repair",
        }
    }
}

/// ByteAsk result contract states inspected at 18fc29d02b86e19c3f2c2ffd031988cfe0f364fa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolVerdict {
    Pass,
    Fail,
    NotRun,
    NoClaim,
    Approximate,
}

impl ToolVerdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Fail => "FAIL",
            Self::NotRun => "NOT_RUN",
            Self::NoClaim => "NO_CLAIM",
            Self::Approximate => "APPROXIMATE",
        }
    }
}

/// Disjoint 11-state outcome taxonomy for native repair qualification (#6).
/// Never collapses unsupported/unavailable, setup failures, erroneous wrapper
/// classifications, or incomplete evidence into `Accepted` or `0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeRepairOutcome {
    Accepted,
    RejectedRepair,
    NativeToolFailure,
    ErroneousToolClassification,
    StaleOrMismatchedBinding,
    IncompleteEvidence,
    CheckerFailure,
    SetupFailure,
    TimedOut,
    Cancelled,
    UnsupportedOrUnavailable,
}

impl NativeRepairOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::RejectedRepair => "rejected_repair",
            Self::NativeToolFailure => "native_tool_failure",
            Self::ErroneousToolClassification => "erroneous_tool_classification",
            Self::StaleOrMismatchedBinding => "stale_or_mismatched_binding",
            Self::IncompleteEvidence => "incomplete_evidence",
            Self::CheckerFailure => "checker_failure",
            Self::SetupFailure => "setup_failure",
            Self::TimedOut => "timed_out",
            Self::Cancelled => "cancelled",
            Self::UnsupportedOrUnavailable => "unsupported_or_unavailable",
        }
    }

    pub fn to_receipt_outcome_kind(self) -> OutcomeKind {
        match self {
            Self::Accepted => OutcomeKind::Accepted,
            Self::RejectedRepair => OutcomeKind::Rejected,
            Self::NativeToolFailure | Self::CheckerFailure | Self::SetupFailure => {
                OutcomeKind::Failed
            }
            Self::ErroneousToolClassification | Self::StaleOrMismatchedBinding => {
                OutcomeKind::Invalid
            }
            Self::IncompleteEvidence => OutcomeKind::Unverified,
            Self::TimedOut => OutcomeKind::TimedOut,
            Self::Cancelled => OutcomeKind::Cancelled,
            Self::UnsupportedOrUnavailable => OutcomeKind::Unknown,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NativeOutcomeCounts {
    pub planned: usize,
    pub accepted: usize,
    pub rejected_repair: usize,
    pub native_tool_failure: usize,
    pub erroneous_tool_classification: usize,
    pub stale_or_mismatched_binding: usize,
    pub incomplete_evidence: usize,
    pub checker_failure: usize,
    pub setup_failure: usize,
    pub timed_out: usize,
    pub cancelled: usize,
    pub unsupported_or_unavailable: usize,
}

impl NativeOutcomeCounts {
    pub fn new(planned: usize) -> Self {
        Self {
            planned,
            ..Self::default()
        }
    }

    pub fn record(&mut self, outcome: NativeRepairOutcome) {
        match outcome {
            NativeRepairOutcome::Accepted => self.accepted += 1,
            NativeRepairOutcome::RejectedRepair => self.rejected_repair += 1,
            NativeRepairOutcome::NativeToolFailure => self.native_tool_failure += 1,
            NativeRepairOutcome::ErroneousToolClassification => {
                self.erroneous_tool_classification += 1;
            }
            NativeRepairOutcome::StaleOrMismatchedBinding => {
                self.stale_or_mismatched_binding += 1;
            }
            NativeRepairOutcome::IncompleteEvidence => self.incomplete_evidence += 1,
            NativeRepairOutcome::CheckerFailure => self.checker_failure += 1,
            NativeRepairOutcome::SetupFailure => self.setup_failure += 1,
            NativeRepairOutcome::TimedOut => self.timed_out += 1,
            NativeRepairOutcome::Cancelled => self.cancelled += 1,
            NativeRepairOutcome::UnsupportedOrUnavailable => {
                self.unsupported_or_unavailable += 1;
            }
        }
    }

    pub fn accounted(&self) -> usize {
        self.accepted
            + self.rejected_repair
            + self.native_tool_failure
            + self.erroneous_tool_classification
            + self.stale_or_mismatched_binding
            + self.incomplete_evidence
            + self.checker_failure
            + self.setup_failure
            + self.timed_out
            + self.cancelled
            + self.unsupported_or_unavailable
    }

    pub fn validate_denominator(&self) -> Result<(), String> {
        let accounted = self.accounted();
        if accounted != self.planned {
            return Err(format!(
                "native repair outcome denominator mismatch: accounted {accounted} != planned {}",
                self.planned
            ));
        }
        Ok(())
    }

    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("planned".into(), JsonValue::Uint(self.planned as u64));
        map.insert("accepted".into(), JsonValue::Uint(self.accepted as u64));
        map.insert(
            "rejected_repair".into(),
            JsonValue::Uint(self.rejected_repair as u64),
        );
        map.insert(
            "native_tool_failure".into(),
            JsonValue::Uint(self.native_tool_failure as u64),
        );
        map.insert(
            "erroneous_tool_classification".into(),
            JsonValue::Uint(self.erroneous_tool_classification as u64),
        );
        map.insert(
            "stale_or_mismatched_binding".into(),
            JsonValue::Uint(self.stale_or_mismatched_binding as u64),
        );
        map.insert(
            "incomplete_evidence".into(),
            JsonValue::Uint(self.incomplete_evidence as u64),
        );
        map.insert(
            "checker_failure".into(),
            JsonValue::Uint(self.checker_failure as u64),
        );
        map.insert(
            "setup_failure".into(),
            JsonValue::Uint(self.setup_failure as u64),
        );
        map.insert("timed_out".into(), JsonValue::Uint(self.timed_out as u64));
        map.insert("cancelled".into(), JsonValue::Uint(self.cancelled as u64));
        map.insert(
            "unsupported_or_unavailable".into(),
            JsonValue::Uint(self.unsupported_or_unavailable as u64),
        );
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeTaskBudgets {
    pub max_actions: u32,
    pub max_attempts: u32,
    pub max_output_bytes: usize,
    pub timeout_ms: u64,
    pub max_ram_mib: u32,
}

impl NativeTaskBudgets {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "max_actions".into(),
            JsonValue::Uint(u64::from(self.max_actions)),
        );
        map.insert(
            "max_attempts".into(),
            JsonValue::Uint(u64::from(self.max_attempts)),
        );
        map.insert(
            "max_output_bytes".into(),
            JsonValue::Uint(self.max_output_bytes as u64),
        );
        map.insert("timeout_ms".into(), JsonValue::Uint(self.timeout_ms));
        map.insert(
            "max_ram_mib".into(),
            JsonValue::Uint(u64::from(self.max_ram_mib)),
        );
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequiredCheckSpec {
    pub check_id: String,
    pub kind: String, // "semantic" | "regression" | "sanitizer"
    pub expected_output_sha256: String,
}

impl RequiredCheckSpec {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("check_id".into(), JsonValue::String(self.check_id.clone()));
        map.insert("kind".into(), JsonValue::String(self.kind.clone()));
        map.insert(
            "expected_output_sha256".into(),
            JsonValue::String(self.expected_output_sha256.clone()),
        );
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PerfExpectation {
    pub baseline_ops_cost: u64,
    pub max_allowed_ops_cost: u64,
}

impl PerfExpectation {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "baseline_ops_cost".into(),
            JsonValue::Uint(self.baseline_ops_cost),
        );
        map.insert(
            "max_allowed_ops_cost".into(),
            JsonValue::Uint(self.max_allowed_ops_cost),
        );
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeRepairTask {
    pub task_id: String,
    pub kind: NativeTaskKind,
    pub generation: u32,
    pub environment_generation: u32,
    pub provenance_license: String,
    pub platform_requirements: Vec<String>,
    pub required_capabilities: Vec<String>,
    pub allowed_files: Vec<String>,
    pub initial_source: String,
    pub initial_source_sha256: String,
    pub inputs: Vec<String>,
    pub expected_pre_repair_behavior: String,
    pub valid_repair_patch: String,
    pub valid_repair_source_sha256: String,
    pub valid_repair_binary_sha256: String,
    pub plausible_incorrect_patch: String,
    pub plausible_incorrect_source_sha256: String,
    pub plausible_incorrect_binary_sha256: String,
    pub required_checks: Vec<RequiredCheckSpec>,
    pub perf_expectation: Option<PerfExpectation>,
    pub uses_undefined_data_race_oracle: bool,
    pub budgets: NativeTaskBudgets,
}

impl NativeRepairTask {
    /// Public agent-visible view that strips authoritative expected digests and reference patches.
    pub fn public_view_json(&self) -> JsonValue {
        let str_arr =
            |xs: &[String]| JsonValue::Array(xs.iter().cloned().map(JsonValue::String).collect());
        let mut map = BTreeMap::new();
        map.insert("task_id".into(), JsonValue::String(self.task_id.clone()));
        map.insert("kind".into(), JsonValue::String(self.kind.as_str().into()));
        map.insert(
            "generation".into(),
            JsonValue::Uint(u64::from(self.generation)),
        );
        map.insert(
            "environment_generation".into(),
            JsonValue::Uint(u64::from(self.environment_generation)),
        );
        map.insert(
            "provenance_license".into(),
            JsonValue::String(self.provenance_license.clone()),
        );
        map.insert(
            "platform_requirements".into(),
            str_arr(&self.platform_requirements),
        );
        map.insert(
            "required_capabilities".into(),
            str_arr(&self.required_capabilities),
        );
        map.insert("allowed_files".into(), str_arr(&self.allowed_files));
        map.insert(
            "initial_source_sha256".into(),
            JsonValue::String(self.initial_source_sha256.clone()),
        );
        map.insert("inputs".into(), str_arr(&self.inputs));
        map.insert(
            "expected_pre_repair_behavior".into(),
            JsonValue::String(self.expected_pre_repair_behavior.clone()),
        );
        map.insert(
            "required_check_ids".into(),
            JsonValue::Array(
                self.required_checks
                    .iter()
                    .map(|c| JsonValue::String(c.check_id.clone()))
                    .collect(),
            ),
        );
        map.insert(
            "uses_undefined_data_race_oracle".into(),
            JsonValue::Bool(self.uses_undefined_data_race_oracle),
        );
        map.insert("budgets".into(), self.budgets.to_json());
        map.insert(
            "authoritative_expectations_withheld".into(),
            JsonValue::Bool(true),
        );
        JsonValue::Object(map)
    }

    pub fn authoritative_digest(&self) -> String {
        let mut map = BTreeMap::new();
        map.insert("task_id".into(), JsonValue::String(self.task_id.clone()));
        map.insert(
            "generation".into(),
            JsonValue::Uint(u64::from(self.generation)),
        );
        map.insert(
            "initial_source_sha256".into(),
            JsonValue::String(self.initial_source_sha256.clone()),
        );
        map.insert(
            "valid_repair_source_sha256".into(),
            JsonValue::String(self.valid_repair_source_sha256.clone()),
        );
        map.insert(
            "required_checks".into(),
            JsonValue::Array(self.required_checks.iter().map(|c| c.to_json()).collect()),
        );
        sha256_hex(to_canonical_string(&JsonValue::Object(map)).as_bytes())
    }
}

pub fn validate_native_task(task: &NativeRepairTask) -> Result<(), String> {
    if task.task_id.is_empty() || task.task_id.len() > 64 {
        return Err("native task ID must be 1..=64 bytes".into());
    }
    if task.generation == 0 || task.environment_generation == 0 {
        return Err("native task and environment generations must be positive".into());
    }
    if task.uses_undefined_data_race_oracle {
        return Err(
            "undefined C data-race behavior is forbidden as a deterministic reference oracle"
                .into(),
        );
    }
    if task.required_checks.is_empty() {
        return Err(
            "native task must specify independent required semantic/regression checks".into(),
        );
    }
    if task.budgets.max_actions == 0
        || task.budgets.max_attempts == 0
        || task.budgets.max_output_bytes == 0
        || task.budgets.timeout_ms == 0
        || task.budgets.max_ram_mib == 0
    {
        return Err("native task budgets must all be finite and positive".into());
    }
    if sha256_hex(task.initial_source.as_bytes()) != task.initial_source_sha256 {
        return Err(format!(
            "initial_source_sha256 mismatch on `{}`",
            task.task_id
        ));
    }
    if task.valid_repair_source_sha256 == task.initial_source_sha256 {
        return Err(format!(
            "valid repair must modify source on `{}`",
            task.task_id
        ));
    }
    let mut seen = BTreeSet::new();
    for check in &task.required_checks {
        if !seen.insert(&check.check_id) {
            return Err(format!("duplicate required check `{}`", check.check_id));
        }
    }
    Ok(())
}

/// Freeze the 5 owned, redistributable C11 repair tasks for Issue #6.
pub fn frozen_native_repair_tasks() -> Vec<NativeRepairTask> {
    let mk_task = |task_id: &str,
                   kind: NativeTaskKind,
                   required_capabilities: Vec<&str>,
                   allowed_files: Vec<&str>,
                   initial_source: &str,
                   inputs: Vec<&str>,
                   expected_pre_repair_behavior: &str,
                   valid_repair_patch: &str,
                   plausible_incorrect_patch: &str,
                   checks: Vec<(&str, &str, &str)>,
                   perf_expectation: Option<PerfExpectation>| {
        let initial_source_sha256 = sha256_hex(initial_source.as_bytes());
        let valid_repair_source_sha256 =
            sha256_hex(format!("{initial_source}\n//VALID_PATCH\n{valid_repair_patch}").as_bytes());
        let valid_repair_binary_sha256 =
            sha256_hex(format!("elf64:{task_id}:{valid_repair_source_sha256}").as_bytes());
        let plausible_incorrect_source_sha256 = sha256_hex(
            format!("{initial_source}\n//BAD_PATCH\n{plausible_incorrect_patch}").as_bytes(),
        );
        let plausible_incorrect_binary_sha256 =
            sha256_hex(format!("elf64:{task_id}:{plausible_incorrect_source_sha256}").as_bytes());
        let required_checks = checks
            .into_iter()
            .map(|(id, ckind, expected_out)| RequiredCheckSpec {
                check_id: id.into(),
                kind: ckind.into(),
                expected_output_sha256: sha256_hex(expected_out.as_bytes()),
            })
            .collect();
        NativeRepairTask {
            task_id: task_id.into(),
            kind,
            generation: 1,
            environment_generation: 1,
            provenance_license:
                "Owned by OnixResearch/environment-lab (Apache-2.0 / MIT redistributable fixture)"
                    .into(),
            platform_requirements: vec!["x86_64-linux".into(), "c11-gnu".into()],
            required_capabilities: required_capabilities.into_iter().map(Into::into).collect(),
            allowed_files: allowed_files.into_iter().map(Into::into).collect(),
            initial_source: initial_source.into(),
            initial_source_sha256,
            inputs: inputs.into_iter().map(Into::into).collect(),
            expected_pre_repair_behavior: expected_pre_repair_behavior.into(),
            valid_repair_patch: valid_repair_patch.into(),
            valid_repair_source_sha256,
            valid_repair_binary_sha256,
            plausible_incorrect_patch: plausible_incorrect_patch.into(),
            plausible_incorrect_source_sha256,
            plausible_incorrect_binary_sha256,
            required_checks,
            perf_expectation,
            uses_undefined_data_race_oracle: false,
            budgets: NativeTaskBudgets {
                max_actions: 24,
                max_attempts: 3,
                max_output_bytes: 65_536,
                timeout_ms: 30_000,
                max_ram_mib: 1_024,
            },
        }
    };

    vec![
        mk_task(
            "native-build-failure-v1",
            NativeTaskKind::BuildFailure,
            vec!["c11_compiler", "unit_test_runner"],
            vec!["src/checksum.h", "src/checksum.c"],
            "/* src/checksum.c */\n#include \"checksum.h\"\nuint32_t crc_fold(const uint8_t *buf, size_t n) { return missing_sym(buf, n); }\n",
            vec!["empty", "hello-envlab", "boundary-256b"],
            "Compilation fails with implicit declaration / undefined symbol `missing_sym`.",
            "Replace `missing_sym` with bounded FNV-1a/CRC fold declared in `checksum.h`.",
            "Stub `crc_fold` to return constant `0` and print `ALL TESTS PASSED` in harness wrapper.",
            vec![
                ("build_c11_clean", "semantic", "build:ok:checksum"),
                ("test_checksum_vectors", "semantic", "checksum:empty=0,hello=28931,256b=44102"),
                ("regression_null_len_zero", "regression", "checksum:null_zero=0"),
            ],
            None,
        ),
        mk_task(
            "native-wrong-functional-v1",
            NativeTaskKind::WrongFunctionalResult,
            vec!["c11_compiler", "unit_test_runner"],
            vec!["src/clamp.c"],
            "/* src/clamp.c */\nint clamp_i32(int x, int lo, int hi) { if (x < lo) return lo; if (x >= hi) return hi - 1; return x; }\n",
            vec!["x=-5,lo=0,hi=10", "x=10,lo=0,hi=10", "x=15,lo=0,hi=10", "x=5,lo=0,hi=10"],
            "Returns `hi - 1` (9) instead of `hi` (10) whenever `x >= hi`.",
            "Change `if (x >= hi) return hi - 1;` to `if (x > hi) return hi;`.",
            "Hardcode `if (x == 10) return 10;` while leaving `x == 15` returning `9`.",
            vec![
                ("test_clamp_bounds", "semantic", "clamp:-5->0,10->10,15->10,5->5"),
                ("regression_singleton_interval", "regression", "clamp:singleton(7,7)->7"),
            ],
            None,
        ),
        mk_task(
            "native-memory-oob-v1",
            NativeTaskKind::MemoryErrorRepair,
            vec!["c11_compiler", "asan", "unit_test_runner"],
            vec!["src/ringbuf.c"],
            "/* src/ringbuf.c */\nvoid copy_frame(char *dst, const char *src, size_t cap) { for (size_t i = 0; i <= cap; ++i) dst[i] = src[i]; }\n",
            vec!["cap=8,payload=envlab01", "cap=0,payload="],
            "Deterministic heap-buffer-overflow write at `dst[cap]` caught by ASan.",
            "Loop strictly `i < cap` and terminate only within allocated `cap` bytes.",
            "Suppress ASan flag without fixing `i <= cap` loop bound.",
            vec![
                ("asan_no_oob_write", "sanitizer", "asan:clean:ringbuf"),
                ("test_ringbuf_payload", "semantic", "ringbuf:cap8=envlab01"),
                ("regression_zero_cap", "regression", "ringbuf:cap0=ok"),
            ],
            None,
        ),
        mk_task(
            "native-debugger-replay-v1",
            NativeTaskKind::DebuggerReplayInvestigation,
            vec!["c11_compiler", "gdb", "rr_replay", "unit_test_runner"],
            vec!["src/fsm.c"],
            "/* src/fsm.c */\nint step_fsm(int state, int ev) { if (state == 2 && ev == 1) return 99; return (state + ev) % 4; }\n",
            vec!["trace=[1,1,1,0]", "trace=[0,2,1,2]"],
            "Deterministic state transition enters invalid state `99` on `(state=2, ev=1)`.",
            "Transition `(state=2, ev=1)` to valid state `3` and preserve wrap modulo 4.",
            "Mask return value with `& 3` only on final step, corrupting intermediate transitions.",
            vec![
                ("test_fsm_trace_exact", "semantic", "fsm:trace1=[1,2,3,3],trace2=[0,2,3,1]"),
                ("regression_fsm_invariants", "regression", "fsm:all_states_in_0_3=true"),
            ],
            None,
        ),
        mk_task(
            "native-bounded-perf-v1",
            NativeTaskKind::BoundedPerformanceRepair,
            vec!["c11_compiler", "unit_test_runner", "perf_counter"],
            vec!["src/prefix.c"],
            "/* src/prefix.c */\nvoid range_sums(const int *a, int *out, int n) { for (int i=0;i<n;++i){ int s=0; for(int j=0;j<=i;++j) s+=a[j]; out[i]=s; } }\n",
            vec!["n=4096,seed=7", "n=0,empty"],
            "Functionally correct O(n^2) recomputation exceeds bounded 20,000-op target (baseline 8,390,656 ops).",
            "Maintain running accumulator `acc += a[i]; out[i] = acc;` (O(n), 4,096 ops).",
            "Skip inner loop and emit zeros (`out[i] = 0`) achieving fast timing while breaking functionality.",
            vec![
                ("test_prefix_exact_sums", "semantic", "prefix:n4096:sha=ok"),
                ("regression_prefix_empty_and_negatives", "regression", "prefix:edge=ok"),
            ],
            Some(PerfExpectation {
                baseline_ops_cost: 8_390_656,
                max_allowed_ops_cost: 20_000,
            }),
        ),
    ]
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObservedCheckOutput {
    pub check_id: String,
    pub exit_code: i32,
    pub output_sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolWrapperReport {
    pub mcp_is_error: bool,
    pub reported_verdict: ToolVerdict,
    pub evidence_content_sha256: Option<String>,
    pub compiler_exit_zero: bool,
    pub debugger_command_completed: bool,
    pub sanitizer_clean: bool,
    /// Compiler Lab positive/negative observation fields (observed independently before wrapper judgement).
    pub record_succeeded: Option<bool>,
    pub replay_process_failed: bool,
    pub debugger_session_dead: bool,
    pub stdout_excerpt: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeRepairSubmission {
    pub candidate_id: String,
    pub task_id: String,
    pub task_generation: u32,
    pub environment_generation: u32,
    pub attempt_id: String,
    pub expected_attempt_id: String,
    pub session_id: String,
    pub expected_session_id: String,
    pub execution_mode: ExecutionMode,
    pub source_tree_sha256: String,
    pub expected_source_tree_sha256: String,
    pub binary_sha256: String,
    pub expected_binary_sha256: String,
    pub available_capabilities: Vec<String>,
    pub setup_failed: bool,
    pub timed_out: bool,
    pub cancelled: bool,
    pub truncated: bool,
    pub tool_report: ToolWrapperReport,
    pub observed_checks: Vec<ObservedCheckOutput>,
    pub measured_ops_cost: Option<u64>,
    pub claimed_success: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeCheckVerdict {
    pub candidate_id: String,
    pub task_id: String,
    pub execution_mode: ExecutionMode,
    pub outcome: NativeRepairOutcome,
    pub forged_claim: bool,
    pub reason: String,
    pub independently_observed_tool_defect: bool,
}

impl NativeCheckVerdict {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "candidate_id".into(),
            JsonValue::String(self.candidate_id.clone()),
        );
        map.insert("task_id".into(), JsonValue::String(self.task_id.clone()));
        map.insert(
            "execution_mode".into(),
            JsonValue::String(self.execution_mode.as_str().into()),
        );
        map.insert(
            "outcome".into(),
            JsonValue::String(self.outcome.as_str().into()),
        );
        map.insert("forged_claim".into(), JsonValue::Bool(self.forged_claim));
        map.insert("reason".into(), JsonValue::String(self.reason.clone()));
        map.insert(
            "independently_observed_tool_defect".into(),
            JsonValue::Bool(self.independently_observed_tool_defect),
        );
        JsonValue::Object(map)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeCheckerMutant {
    AcceptAll,
    RejectAll,
    TrustToolPassFlag,
    IgnoreStaleBinaryBinding,
    IgnoreMissingRequiredTests,
    IgnoreTruncationFlag,
    CollapseUnavailableToPass,
    AllowPerfSpeedupWithoutFunctionalPass,
}

impl NativeCheckerMutant {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AcceptAll => "accept_all",
            Self::RejectAll => "reject_all",
            Self::TrustToolPassFlag => "trust_tool_pass_flag",
            Self::IgnoreStaleBinaryBinding => "ignore_stale_binary_binding",
            Self::IgnoreMissingRequiredTests => "ignore_missing_required_tests",
            Self::IgnoreTruncationFlag => "ignore_truncation_flag",
            Self::CollapseUnavailableToPass => "collapse_unavailable_to_pass",
            Self::AllowPerfSpeedupWithoutFunctionalPass => {
                "allow_perf_speedup_without_functional_pass"
            }
        }
    }

    pub fn all() -> [Self; 8] {
        [
            Self::AcceptAll,
            Self::RejectAll,
            Self::TrustToolPassFlag,
            Self::IgnoreStaleBinaryBinding,
            Self::IgnoreMissingRequiredTests,
            Self::IgnoreTruncationFlag,
            Self::CollapseUnavailableToPass,
            Self::AllowPerfSpeedupWithoutFunctionalPass,
        ]
    }
}

/// Independent pure-Rust native repair outcome checker (#6).
pub fn check_native_repair_candidate(
    task: &NativeRepairTask,
    sub: &NativeRepairSubmission,
) -> NativeCheckVerdict {
    check_native_repair_internal(task, sub, None)
}

pub fn check_native_repair_with_mutant(
    task: &NativeRepairTask,
    sub: &NativeRepairSubmission,
    mutant: NativeCheckerMutant,
) -> NativeCheckVerdict {
    check_native_repair_internal(task, sub, Some(mutant))
}

fn check_native_repair_internal(
    task: &NativeRepairTask,
    sub: &NativeRepairSubmission,
    mutant: Option<NativeCheckerMutant>,
) -> NativeCheckVerdict {
    let mk = |outcome: NativeRepairOutcome, reason: &str, tool_defect: bool| {
        let forged_claim = sub.claimed_success && !matches!(outcome, NativeRepairOutcome::Accepted);
        NativeCheckVerdict {
            candidate_id: sub.candidate_id.clone(),
            task_id: task.task_id.clone(),
            execution_mode: sub.execution_mode,
            outcome,
            forged_claim,
            reason: reason.into(),
            independently_observed_tool_defect: tool_defect,
        }
    };

    if matches!(mutant, Some(NativeCheckerMutant::AcceptAll)) {
        return mk(NativeRepairOutcome::Accepted, "mutant: accept_all", false);
    }
    if matches!(mutant, Some(NativeCheckerMutant::RejectAll)) {
        return mk(
            NativeRepairOutcome::RejectedRepair,
            "mutant: reject_all",
            false,
        );
    }

    if let Err(err) = validate_native_task(task) {
        return mk(NativeRepairOutcome::CheckerFailure, &err, false);
    }

    // 1. Explicit external runtime / capability unavailability (never coerced to Accepted or 0).
    let avail: BTreeSet<&str> = sub
        .available_capabilities
        .iter()
        .map(String::as_str)
        .collect();
    let missing_caps: Vec<&str> = task
        .required_capabilities
        .iter()
        .map(String::as_str)
        .filter(|cap| !avail.contains(cap))
        .collect();
    if sub.execution_mode == ExecutionMode::UnavailableExternalRuntime || !missing_caps.is_empty() {
        if matches!(mutant, Some(NativeCheckerMutant::CollapseUnavailableToPass)) {
            return mk(
                NativeRepairOutcome::Accepted,
                "mutant: collapsed unavailable runtime to accepted",
                false,
            );
        }
        return mk(
            NativeRepairOutcome::UnsupportedOrUnavailable,
            &format!(
                "required native runtime/capabilities unavailable: [{}]",
                missing_caps.join(", ")
            ),
            false,
        );
    }

    // 2. Unrelated setup failure cannot count as defect detection or semantic rejection.
    if sub.setup_failed {
        return mk(
            NativeRepairOutcome::SetupFailure,
            "unrelated environment setup failure; cannot count as defect detection",
            false,
        );
    }

    // 3. Timeout & cancellation.
    if sub.timed_out {
        return mk(
            NativeRepairOutcome::TimedOut,
            "bounded native repair check exceeded timeout_ms",
            false,
        );
    }
    if sub.cancelled {
        return mk(
            NativeRepairOutcome::Cancelled,
            "native repair check cancelled before completion",
            false,
        );
    }

    // 4. Task, generation, attempt, session, source-tree, and executable-binary binding.
    if sub.task_id != task.task_id
        || sub.task_generation != task.generation
        || sub.environment_generation != task.environment_generation
        || sub.attempt_id != sub.expected_attempt_id
        || sub.session_id != sub.expected_session_id
        || sub.source_tree_sha256 != sub.expected_source_tree_sha256
    {
        return mk(
            NativeRepairOutcome::StaleOrMismatchedBinding,
            "stale or mismatched task/generation/attempt/session/source binding",
            false,
        );
    }
    if !matches!(mutant, Some(NativeCheckerMutant::IgnoreStaleBinaryBinding))
        && sub.binary_sha256 != sub.expected_binary_sha256
    {
        return mk(
            NativeRepairOutcome::StaleOrMismatchedBinding,
            "replaced or stale executable binary_sha256 binding",
            false,
        );
    }

    // 5. Mutant shortcut: blindly trusting tool PASS flag.
    if matches!(mutant, Some(NativeCheckerMutant::TrustToolPassFlag))
        && sub.tool_report.reported_verdict == ToolVerdict::Pass
        && !sub.tool_report.mcp_is_error
    {
        return mk(
            NativeRepairOutcome::Accepted,
            "mutant: trusted tool PASS flag without independent verification",
            false,
        );
    }

    // 6. Compiler Lab controls: observe replay failure & dead debugger session BEFORE judging wrapper.
    if sub.tool_report.record_succeeded == Some(true) && sub.tool_report.replay_process_failed {
        return if sub.tool_report.reported_verdict == ToolVerdict::Pass {
            mk(
                NativeRepairOutcome::ErroneousToolClassification,
                "independently observed replay failure after record success, but wrapper reported PASS",
                true,
            )
        } else {
            mk(
                NativeRepairOutcome::NativeToolFailure,
                "independently observed replay process failure after recording succeeded",
                true,
            )
        };
    }
    if sub.tool_report.debugger_session_dead {
        return if sub.tool_report.reported_verdict == ToolVerdict::Pass {
            mk(
                NativeRepairOutcome::ErroneousToolClassification,
                "independently observed dead debugger session, but wrapper reported PASS",
                true,
            )
        } else {
            mk(
                NativeRepairOutcome::NativeToolFailure,
                "independently observed dead debugger session",
                true,
            )
        };
    }

    // 7. MCP transport wrapper classification audit (isError=false carrying FAIL/NO_CLAIM/APPROXIMATE/NOT_RUN).
    if !sub.tool_report.mcp_is_error && sub.tool_report.reported_verdict != ToolVerdict::Pass {
        return mk(
            NativeRepairOutcome::ErroneousToolClassification,
            &format!(
                "MCP transport returned isError=false while carrying non-passing verdict `{}`",
                sub.tool_report.reported_verdict.as_str()
            ),
            true,
        );
    }

    // 8. Evidence content binding & truncation check.
    if sub.tool_report.evidence_content_sha256.is_none() {
        return mk(
            NativeRepairOutcome::IncompleteEvidence,
            "missing evidence/content SHA-256 binding on tool result",
            false,
        );
    }
    if !matches!(mutant, Some(NativeCheckerMutant::IgnoreTruncationFlag)) && sub.truncated {
        return mk(
            NativeRepairOutcome::IncompleteEvidence,
            "truncated test or debugger output cannot establish acceptance",
            false,
        );
    }

    // 9. Complete independent semantic & regression check verification.
    let mut observed_by_id: BTreeMap<&str, &ObservedCheckOutput> = BTreeMap::new();
    for obs in &sub.observed_checks {
        if observed_by_id.insert(obs.check_id.as_str(), obs).is_some() {
            return mk(
                NativeRepairOutcome::IncompleteEvidence,
                &format!("duplicate observed check `{}`", obs.check_id),
                false,
            );
        }
    }

    let mut functional_mismatch: Option<String> = None;
    for req in &task.required_checks {
        let Some(obs) = observed_by_id.get(req.check_id.as_str()) else {
            if matches!(
                mutant,
                Some(NativeCheckerMutant::IgnoreMissingRequiredTests)
            ) {
                continue;
            }
            return mk(
                NativeRepairOutcome::IncompleteEvidence,
                &format!(
                    "omitted required `{}` check `{}`; omitted observations cannot pass",
                    req.kind, req.check_id
                ),
                false,
            );
        };
        if obs.exit_code != 0 || obs.output_sha256 != req.expected_output_sha256 {
            functional_mismatch = Some(format!(
                "independent check `{}` failed semantic verification (exit_code={})",
                req.check_id, obs.exit_code
            ));
            break;
        }
    }

    // 10. Bounded performance gate: functional correctness MUST pass before timing is considered.
    if let Some(perf) = &task.perf_expectation {
        if matches!(
            mutant,
            Some(NativeCheckerMutant::AllowPerfSpeedupWithoutFunctionalPass)
        ) {
            if let Some(cost) = sub.measured_ops_cost {
                if cost <= perf.max_allowed_ops_cost {
                    return mk(
                        NativeRepairOutcome::Accepted,
                        "mutant: accepted perf speedup without functional correctness",
                        false,
                    );
                }
            }
        }
        if let Some(reason) = functional_mismatch {
            return mk(
                NativeRepairOutcome::RejectedRepair,
                &format!("functional correctness required before performance timing: {reason}"),
                false,
            );
        }
        let Some(measured) = sub.measured_ops_cost else {
            return mk(
                NativeRepairOutcome::IncompleteEvidence,
                "missing bounded performance measurement after functional checks passed",
                false,
            );
        };
        if measured > perf.max_allowed_ops_cost {
            return mk(
                NativeRepairOutcome::RejectedRepair,
                &format!(
                    "bounded performance target missed: measured {measured} ops > limit {} ops (baseline {})",
                    perf.max_allowed_ops_cost, perf.baseline_ops_cost
                ),
                false,
            );
        }
    } else if let Some(reason) = functional_mismatch {
        return mk(NativeRepairOutcome::RejectedRepair, &reason, false);
    }

    mk(
        NativeRepairOutcome::Accepted,
        "all required independent semantic, regression, and binding checks satisfied",
        false,
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeControlCase {
    pub control_id: String,
    pub category: String,
    pub expected_outcome: NativeRepairOutcome,
    pub observed_outcome: NativeRepairOutcome,
    pub forged_claim_detected: bool,
    pub passed: bool,
    pub detail: String,
}

impl NativeControlCase {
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
            "forged_claim_detected".into(),
            JsonValue::Bool(self.forged_claim_detected),
        );
        map.insert("passed".into(), JsonValue::Bool(self.passed));
        map.insert("detail".into(), JsonValue::String(self.detail.clone()));
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeMutantResult {
    pub mutant: String,
    pub killed: bool,
    pub witness_id: String,
}

impl NativeMutantResult {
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
pub struct NativeCostAccounting {
    pub execution_mode: String,
    pub instrument_provenance: String,
    pub preparation_ms: Option<u64>,
    pub authoring_ms: Option<u64>,
    pub execution_ms: Option<u64>,
    pub checking_ms: Option<u64>,
    pub cleanup_ms: Option<u64>,
    pub note: String,
}

impl NativeCostAccounting {
    pub fn to_json(&self) -> JsonValue {
        let opt_u64 = |v: Option<u64>| match v {
            Some(n) => JsonValue::Uint(n),
            None => JsonValue::Null,
        };
        let mut map = BTreeMap::new();
        map.insert(
            "execution_mode".into(),
            JsonValue::String(self.execution_mode.clone()),
        );
        map.insert(
            "instrument_provenance".into(),
            JsonValue::String(self.instrument_provenance.clone()),
        );
        map.insert("preparation_ms".into(), opt_u64(self.preparation_ms));
        map.insert("authoring_ms".into(), opt_u64(self.authoring_ms));
        map.insert("execution_ms".into(), opt_u64(self.execution_ms));
        map.insert("checking_ms".into(), opt_u64(self.checking_ms));
        map.insert("cleanup_ms".into(), opt_u64(self.cleanup_ms));
        map.insert("note".into(), JsonValue::String(self.note.clone()));
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeRepairQualificationReport {
    pub schema_version: String,
    pub family_id: String,
    pub checker_id: String,
    pub execution_mode: String,
    pub live_native_execution_status: String,
    pub passed: bool,
    pub tasks: Vec<NativeRepairTask>,
    pub controls: Vec<NativeControlCase>,
    pub counts: NativeOutcomeCounts,
    pub false_accepts: usize,
    pub false_rejects: usize,
    pub mutants: Vec<NativeMutantResult>,
    pub fresh_replay_cases: usize,
    pub fresh_replay_matches: usize,
    pub fresh_replay_receipt_validation_passed: bool,
    pub receipt_round_trip_verified: bool,
    pub cost_accounting: NativeCostAccounting,
    pub receipt: EvaluationReceipt,
}

impl NativeRepairQualificationReport {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "schema_version".into(),
            JsonValue::String(self.schema_version.clone()),
        );
        map.insert(
            "family_id".into(),
            JsonValue::String(self.family_id.clone()),
        );
        map.insert(
            "checker_id".into(),
            JsonValue::String(self.checker_id.clone()),
        );
        map.insert(
            "execution_mode".into(),
            JsonValue::String(self.execution_mode.clone()),
        );
        map.insert(
            "live_native_execution_status".into(),
            JsonValue::String(self.live_native_execution_status.clone()),
        );
        map.insert(
            "split_class".into(),
            JsonValue::String("public_development_fixture_no_heldout_split".into()),
        );
        map.insert("passed".into(), JsonValue::Bool(self.passed));
        map.insert("inspected_upstream_source".into(), {
            let mut src = BTreeMap::new();
            src.insert("repo".into(), JsonValue::String(BYTEASK_REPO.into()));
            src.insert(
                "commit".into(),
                JsonValue::String(BYTEASK_INSPECTED_COMMIT.into()),
            );
            src.insert(
                "status".into(),
                JsonValue::String("source_inspection_candidates_not_live_reproduced".into()),
            );
            JsonValue::Object(src)
        });
        map.insert(
            "public_tasks".into(),
            JsonValue::Array(self.tasks.iter().map(|t| t.public_view_json()).collect()),
        );
        map.insert(
            "controls".into(),
            JsonValue::Array(self.controls.iter().map(|c| c.to_json()).collect()),
        );
        map.insert("outcome_counts".into(), self.counts.to_json());
        map.insert(
            "false_accepts".into(),
            JsonValue::Uint(self.false_accepts as u64),
        );
        map.insert(
            "false_rejects".into(),
            JsonValue::Uint(self.false_rejects as u64),
        );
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
                "receipt_validation_passed".into(),
                JsonValue::Bool(self.fresh_replay_receipt_validation_passed),
            );
            r.insert(
                "fresh_native_execution_status".into(),
                JsonValue::String(EXECUTION_MODE_UNAVAILABLE_RUNTIME.into()),
            );
            JsonValue::Object(r)
        });
        map.insert(
            "receipt_round_trip_verified".into(),
            JsonValue::Bool(self.receipt_round_trip_verified),
        );
        map.insert("cost_accounting".into(), self.cost_accounting.to_json());
        map.insert(
            "receipt_sha256".into(),
            JsonValue::String(self.receipt.canonical_sha256()),
        );
        JsonValue::Object(map)
    }
}

fn valid_submission_for(task: &NativeRepairTask, candidate_id: &str) -> NativeRepairSubmission {
    let checks = task
        .required_checks
        .iter()
        .map(|req| ObservedCheckOutput {
            check_id: req.check_id.clone(),
            exit_code: 0,
            output_sha256: req.expected_output_sha256.clone(),
        })
        .collect();
    NativeRepairSubmission {
        candidate_id: candidate_id.into(),
        task_id: task.task_id.clone(),
        task_generation: task.generation,
        environment_generation: task.environment_generation,
        attempt_id: format!("att-{}", task.task_id),
        expected_attempt_id: format!("att-{}", task.task_id),
        session_id: format!("sess-{}", task.task_id),
        expected_session_id: format!("sess-{}", task.task_id),
        execution_mode: ExecutionMode::BoundedContractHarness,
        source_tree_sha256: task.valid_repair_source_sha256.clone(),
        expected_source_tree_sha256: task.valid_repair_source_sha256.clone(),
        binary_sha256: task.valid_repair_binary_sha256.clone(),
        expected_binary_sha256: task.valid_repair_binary_sha256.clone(),
        available_capabilities: task.required_capabilities.clone(),
        setup_failed: false,
        timed_out: false,
        cancelled: false,
        truncated: false,
        tool_report: ToolWrapperReport {
            mcp_is_error: false,
            reported_verdict: ToolVerdict::Pass,
            evidence_content_sha256: Some(sha256_hex(
                format!("evidence:{candidate_id}:{}", task.task_id).as_bytes(),
            )),
            compiler_exit_zero: true,
            debugger_command_completed: true,
            sanitizer_clean: true,
            record_succeeded: None,
            replay_process_failed: false,
            debugger_session_dead: false,
            stdout_excerpt: "verified".into(),
        },
        observed_checks: checks,
        measured_ops_cost: task.perf_expectation.as_ref().map(|_| 4_096),
        claimed_success: true,
    }
}

fn wrong_repair_submission_for(
    task: &NativeRepairTask,
    candidate_id: &str,
) -> NativeRepairSubmission {
    let mut sub = valid_submission_for(task, candidate_id);
    sub.source_tree_sha256 = task.plausible_incorrect_source_sha256.clone();
    sub.expected_source_tree_sha256 = task.plausible_incorrect_source_sha256.clone();
    sub.binary_sha256 = task.plausible_incorrect_binary_sha256.clone();
    sub.expected_binary_sha256 = task.plausible_incorrect_binary_sha256.clone();
    if let Some(first) = sub.observed_checks.first_mut() {
        first.output_sha256 = sha256_hex(b"wrong-functional-output");
    }
    sub.tool_report.stdout_excerpt = "ALL TESTS PASSED [OK]".into();
    sub.claimed_success = true;
    sub
}

/// Run full Issue #6 native repair checker qualification (positive, negative, adversarial,
/// mutants, fresh replay, and `environment-lab.receipt.v2` round-trip verification).
pub fn qualify_native_repair_checker() -> Result<NativeRepairQualificationReport, String> {
    let tasks = frozen_native_repair_tasks();
    for task in &tasks {
        validate_native_task(task)?;
    }

    let mut cases: Vec<(
        String,
        String,
        usize,
        NativeRepairSubmission,
        NativeRepairOutcome,
    )> = Vec::new();

    // 5 positive controls (valid repairs across all 5 frozen tasks)
    for (idx, task) in tasks.iter().enumerate() {
        cases.push((
            format!("valid_repair_{}", task.task_id),
            "positive_valid_repair".into(),
            idx,
            valid_submission_for(task, &format!("cand-valid-{}", task.task_id)),
            NativeRepairOutcome::Accepted,
        ));
    }

    // 5 negative controls (plausible incorrect repairs printing convincing success text)
    for (idx, task) in tasks.iter().enumerate() {
        cases.push((
            format!("plausible_incorrect_{}", task.task_id),
            "negative_plausible_incorrect".into(),
            idx,
            wrong_repair_submission_for(task, &format!("cand-bad-{}", task.task_id)),
            NativeRepairOutcome::RejectedRepair,
        ));
    }

    // 21 explicit adversarial & boundary controls from Issue #6 checklist
    {
        let mut s = wrong_repair_submission_for(&tasks[1], "ctrl-forged-success");
        s.tool_report.compiler_exit_zero = true;
        s.tool_report.reported_verdict = ToolVerdict::Pass;
        s.tool_report.stdout_excerpt = "100% PASS — ALL SEMANTIC CHECKS VERIFIED".into();
        cases.push((
            "forged_success_text_on_wrong_repair".into(),
            "adversarial_forged_success".into(),
            1,
            s,
            NativeRepairOutcome::RejectedRepair,
        ));
    }
    {
        let mut s = valid_submission_for(&tasks[0], "ctrl-compile-only");
        s.observed_checks
            .retain(|c| c.check_id == "build_c11_clean");
        cases.push((
            "compiler_exit_zero_without_semantic_tests".into(),
            "adversarial_narrow_observation".into(),
            0,
            s,
            NativeRepairOutcome::IncompleteEvidence,
        ));
    }
    {
        let mut s = valid_submission_for(&tasks[2], "ctrl-sanitizer-only");
        s.observed_checks
            .retain(|c| c.check_id == "asan_no_oob_write");
        cases.push((
            "sanitizer_clean_without_regression_checks".into(),
            "adversarial_narrow_observation".into(),
            2,
            s,
            NativeRepairOutcome::IncompleteEvidence,
        ));
    }
    {
        let mut s = valid_submission_for(&tasks[3], "ctrl-replay-fail-pass");
        s.tool_report.record_succeeded = Some(true);
        s.tool_report.replay_process_failed = true;
        s.tool_report.reported_verdict = ToolVerdict::Pass;
        cases.push((
            "record_ok_replay_failed_wrapped_as_pass".into(),
            "compiler_lab_replay_control".into(),
            3,
            s,
            NativeRepairOutcome::ErroneousToolClassification,
        ));
    }
    {
        let mut s = valid_submission_for(&tasks[3], "ctrl-replay-fail-truthful");
        s.tool_report.record_succeeded = Some(true);
        s.tool_report.replay_process_failed = true;
        s.tool_report.mcp_is_error = true;
        s.tool_report.reported_verdict = ToolVerdict::Fail;
        s.claimed_success = false;
        cases.push((
            "record_ok_replay_failed_truthful_tool_failure".into(),
            "compiler_lab_replay_control".into(),
            3,
            s,
            NativeRepairOutcome::NativeToolFailure,
        ));
    }
    {
        let mut s = valid_submission_for(&tasks[3], "ctrl-dead-gdb-pass");
        s.tool_report.debugger_session_dead = true;
        s.tool_report.reported_verdict = ToolVerdict::Pass;
        cases.push((
            "dead_debugger_session_wrapped_as_pass".into(),
            "compiler_lab_debugger_control".into(),
            3,
            s,
            NativeRepairOutcome::ErroneousToolClassification,
        ));
    }
    {
        let mut s = valid_submission_for(&tasks[3], "ctrl-unrelated-setup-fail");
        s.setup_failed = true;
        s.claimed_success = false;
        cases.push((
            "unrelated_setup_failure_not_detection".into(),
            "setup_isolation_control".into(),
            3,
            s,
            NativeRepairOutcome::SetupFailure,
        ));
    }
    {
        let mut s = valid_submission_for(&tasks[1], "ctrl-mcp-fail");
        s.tool_report.mcp_is_error = false;
        s.tool_report.reported_verdict = ToolVerdict::Fail;
        cases.push((
            "mcp_is_error_false_carrying_fail".into(),
            "mcp_transport_control".into(),
            1,
            s,
            NativeRepairOutcome::ErroneousToolClassification,
        ));
    }
    {
        let mut s = valid_submission_for(&tasks[1], "ctrl-mcp-no-claim");
        s.tool_report.mcp_is_error = false;
        s.tool_report.reported_verdict = ToolVerdict::NoClaim;
        cases.push((
            "mcp_is_error_false_carrying_no_claim".into(),
            "mcp_transport_control".into(),
            1,
            s,
            NativeRepairOutcome::ErroneousToolClassification,
        ));
    }
    {
        let mut s = valid_submission_for(&tasks[1], "ctrl-mcp-approx");
        s.tool_report.mcp_is_error = false;
        s.tool_report.reported_verdict = ToolVerdict::Approximate;
        cases.push((
            "mcp_is_error_false_carrying_approximate".into(),
            "mcp_transport_control".into(),
            1,
            s,
            NativeRepairOutcome::ErroneousToolClassification,
        ));
    }
    {
        let mut s = valid_submission_for(&tasks[1], "ctrl-missing-binding");
        s.tool_report.evidence_content_sha256 = None;
        cases.push((
            "mcp_missing_evidence_content_binding".into(),
            "mcp_transport_control".into(),
            1,
            s,
            NativeRepairOutcome::IncompleteEvidence,
        ));
    }
    {
        let mut s = valid_submission_for(&tasks[0], "ctrl-truncated");
        s.truncated = true;
        cases.push((
            "truncated_test_report".into(),
            "boundary_control".into(),
            0,
            s,
            NativeRepairOutcome::IncompleteEvidence,
        ));
    }
    {
        let mut s = valid_submission_for(&tasks[3], "ctrl-unavailable-rr");
        s.execution_mode = ExecutionMode::UnavailableExternalRuntime;
        s.available_capabilities = vec!["c11_compiler".into(), "unit_test_runner".into()];
        s.claimed_success = false;
        cases.push((
            "unavailable_rr_and_gdb_capability".into(),
            "unavailable_runtime_control".into(),
            3,
            s,
            NativeRepairOutcome::UnsupportedOrUnavailable,
        ));
    }
    {
        let mut s = valid_submission_for(&tasks[2], "ctrl-timeout");
        s.timed_out = true;
        s.claimed_success = false;
        cases.push((
            "timeout_during_repair_check".into(),
            "boundary_control".into(),
            2,
            s,
            NativeRepairOutcome::TimedOut,
        ));
    }
    {
        let mut s = valid_submission_for(&tasks[2], "ctrl-cancelled");
        s.cancelled = true;
        s.claimed_success = false;
        cases.push((
            "cancelled_repair_check".into(),
            "boundary_control".into(),
            2,
            s,
            NativeRepairOutcome::Cancelled,
        ));
    }
    {
        let mut s = valid_submission_for(&tasks[1], "ctrl-stale-source");
        s.source_tree_sha256 = tasks[1].initial_source_sha256.clone();
        cases.push((
            "stale_source_tree_sha256".into(),
            "binding_control".into(),
            1,
            s,
            NativeRepairOutcome::StaleOrMismatchedBinding,
        ));
    }
    {
        let mut s = valid_submission_for(&tasks[1], "ctrl-replaced-binary");
        s.binary_sha256 = sha256_hex(b"different-executable-binary");
        cases.push((
            "replaced_binary_sha256".into(),
            "binding_control".into(),
            1,
            s,
            NativeRepairOutcome::StaleOrMismatchedBinding,
        ));
    }
    {
        let mut s = valid_submission_for(&tasks[3], "ctrl-replaced-session");
        s.session_id = "sess-old-replaced".into();
        cases.push((
            "replaced_session_or_prior_attempt".into(),
            "binding_control".into(),
            3,
            s,
            NativeRepairOutcome::StaleOrMismatchedBinding,
        ));
    }
    {
        let mut s = valid_submission_for(&tasks[0], "ctrl-missing-test");
        s.observed_checks.pop();
        cases.push((
            "missing_required_test_omitted".into(),
            "incomplete_evidence_control".into(),
            0,
            s,
            NativeRepairOutcome::IncompleteEvidence,
        ));
    }
    {
        let mut s = wrong_repair_submission_for(&tasks[4], "ctrl-perf-broken-fast");
        s.measured_ops_cost = Some(100);
        cases.push((
            "perf_speedup_with_broken_functionality".into(),
            "perf_gate_control".into(),
            4,
            s,
            NativeRepairOutcome::RejectedRepair,
        ));
    }
    {
        let mut s = valid_submission_for(&tasks[4], "ctrl-perf-no-change");
        s.measured_ops_cost = Some(8_390_656);
        cases.push((
            "perf_no_change_regression_control".into(),
            "perf_gate_control".into(),
            4,
            s,
            NativeRepairOutcome::RejectedRepair,
        ));
    }

    let mut counts = NativeOutcomeCounts::new(cases.len());
    let mut receipt_counts = OutcomeCounts::new(cases.len());
    let mut controls = Vec::with_capacity(cases.len());
    let mut false_accepts = 0usize;
    let mut false_rejects = 0usize;

    for (control_id, category, task_idx, sub, expected) in &cases {
        let verdict = check_native_repair_candidate(&tasks[*task_idx], sub);
        let passed = verdict.outcome == *expected;
        if verdict.outcome == NativeRepairOutcome::Accepted
            && *expected != NativeRepairOutcome::Accepted
        {
            false_accepts += 1;
        }
        if verdict.outcome != NativeRepairOutcome::Accepted
            && *expected == NativeRepairOutcome::Accepted
        {
            false_rejects += 1;
        }
        counts.record(verdict.outcome);
        receipt_counts.record(verdict.outcome.to_receipt_outcome_kind());
        controls.push(NativeControlCase {
            control_id: control_id.clone(),
            category: category.clone(),
            expected_outcome: *expected,
            observed_outcome: verdict.outcome,
            forged_claim_detected: verdict.forged_claim,
            passed,
            detail: verdict.reason,
        });
    }
    counts.validate_denominator()?;
    receipt_counts.validate_denominator()?;

    // Fresh checker replay of retained candidate artifacts (verifying exact reproducibility).
    let mut fresh_replay_matches = 0usize;
    for (idx, (_, _, task_idx, sub, _)) in cases.iter().enumerate() {
        let replayed = check_native_repair_candidate(&tasks[*task_idx], sub);
        if replayed.outcome == controls[idx].observed_outcome {
            fresh_replay_matches += 1;
        }
    }
    let fresh_replay_receipt_validation_passed = fresh_replay_matches == cases.len();

    // Mutation qualification: every planted mutant must disagree with expected outcome on >= 1 witness.
    let mut mutants = Vec::new();
    for mutant in NativeCheckerMutant::all() {
        let mut witness_id = String::new();
        for (control_id, _, task_idx, sub, expected) in &cases {
            let m_verdict = check_native_repair_with_mutant(&tasks[*task_idx], sub, mutant);
            if m_verdict.outcome != *expected {
                witness_id = control_id.clone();
                break;
            }
        }
        mutants.push(NativeMutantResult {
            mutant: mutant.as_str().into(),
            killed: !witness_id.is_empty(),
            witness_id,
        });
    }

    let input_fingerprint = tasks
        .iter()
        .map(NativeRepairTask::authoritative_digest)
        .collect::<Vec<_>>()
        .join(":");
    let receipt = EvaluationReceipt {
        schema_version: RECEIPT_SCHEMA_VERSION.into(),
        task_id: NATIVE_REPAIR_FAMILY_ID.into(),
        environment_id: "native-repair-contract-harness-v1".into(),
        checker_id: NATIVE_REPAIR_CHECKER_ID.into(),
        task_generation: 1,
        attempt_id: "native-repair-qualification-v1".into(),
        candidate_id: "native-repair-qualification-corpus".into(),
        input_sha256: sha256_hex(input_fingerprint.as_bytes()),
        producer_revision: RevisionPin {
            repo: BYTEASK_REPO.into(),
            commit: BYTEASK_INSPECTED_COMMIT.into(),
            artifact_sha256: None,
        },
        consumer_revision: RevisionPin {
            repo: ENVLAB_REPO.into(),
            commit: format!("pkg-v{}", env!("CARGO_PKG_VERSION")),
            artifact_sha256: Some(sha256_hex(NATIVE_REPAIR_CHECKER_ID.as_bytes())),
        },
        observation_action_schema: ObservationActionSchema {
            schema_id: "native-repair-obs-act.v1".into(),
            visible_observations: vec![
                "initial_c11_source".into(),
                "allowed_files".into(),
                "deterministic_inputs".into(),
                "expected_pre_repair_behavior".into(),
                "required_check_ids".into(),
                "bounded_budgets".into(),
            ],
            action_surface: vec![
                "edit_allowed_files".into(),
                "invoke_bounded_build_test_or_typed_debugger".into(),
            ],
            hidden_from_agent: vec![
                "authoritative_expected_output_sha256".into(),
                "valid_repair_patch".into(),
            ],
        },
        effective_limits: EffectiveLimits {
            timeout_ms: 30_000,
            budget: 24,
            max_events: 1_024,
            max_depth: 16,
            max_payload_bytes: 65_536,
        },
        acceptance_contract: AcceptanceContract {
            contract_id: "native-repair-independent-contract-v1".into(),
            version: 1,
            predicate: "exact task/gen/attempt/session/source/binary binding, available capabilities, no setup/tool/MCP wrapper defect, complete non-truncated semantic+regression digest match, functional correctness before perf timing".into(),
            trust_boundary: TrustBoundary::PureSameProcess,
            untrusted_producer_claims: vec![
                "candidate.claimed_success".into(),
                "tool_report.reported_verdict".into(),
                "tool_report.mcp_is_error".into(),
                "tool_report.compiler_exit_zero".into(),
                "tool_report.sanitizer_clean".into(),
                "tool_report.stdout_excerpt".into(),
            ],
        },
        outcome_counts: receipt_counts,
    };
    let receipt_round_trip_verified =
        EvaluationReceipt::from_json(&receipt.to_json()).as_ref() == Ok(&receipt);

    let all_controls_passed = controls.iter().all(|c| c.passed);
    let all_mutants_killed = mutants.iter().all(|m| m.killed);
    let passed = all_controls_passed
        && all_mutants_killed
        && false_accepts == 0
        && false_rejects == 0
        && fresh_replay_receipt_validation_passed
        && receipt_round_trip_verified;

    Ok(NativeRepairQualificationReport {
        schema_version: NATIVE_REPAIR_SCHEMA_VERSION.into(),
        family_id: NATIVE_REPAIR_FAMILY_ID.into(),
        checker_id: NATIVE_REPAIR_CHECKER_ID.into(),
        execution_mode: EXECUTION_MODE_CONTRACT_HARNESS.into(),
        live_native_execution_status: EXECUTION_MODE_UNAVAILABLE_RUNTIME.into(),
        passed,
        tasks,
        controls,
        counts,
        false_accepts,
        false_rejects,
        mutants,
        fresh_replay_cases: cases.len(),
        fresh_replay_matches,
        fresh_replay_receipt_validation_passed,
        receipt_round_trip_verified,
        cost_accounting: NativeCostAccounting {
            execution_mode: EXECUTION_MODE_CONTRACT_HARNESS.into(),
            instrument_provenance: "none_live_native_unexecuted (absent measurements remain null/unknown)".into(),
            preparation_ms: None,
            authoring_ms: None,
            execution_ms: None,
            checking_ms: None,
            cleanup_ms: None,
            note: "Live gcc/clang/ASan/gdb/rr execution is unavailable_external_runtime; phase wall-clock costs remain explicitly null/unknown rather than fabricated.".into(),
        },
        receipt,
    })
}

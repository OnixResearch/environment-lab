//! Formal-git Lean 4 model reference & differential git checker contract (#9).
//! Pure Rust core: zero Lean 4 binaries, zero copied proof runners, zero processes/clocks/I/O.
//! Enforces the upstream public-release & security-disclosure embargo gate, strictly separates
//! formal certificate verdicts from runtime differential execution, and never collapses an
//! absent Lean 4 binary (`unavailable_external_runtime`) into `Accepted` or `0`.

use std::collections::BTreeMap;

use crate::json::{to_canonical_string, JsonValue};
use crate::receipt::{
    AcceptanceContract, EffectiveLimits, EvaluationReceipt, ObservationActionSchema, OutcomeCounts,
    OutcomeKind, RevisionPin, TrustBoundary, ENVLAB_REPO, RECEIPT_SCHEMA_VERSION,
};
use crate::sha256::sha256_hex;

pub const FORMAL_GIT_SCHEMA_VERSION: &str = "environment-lab.formal-git-qualification.v1";
pub const FORMAL_GIT_FAMILY_ID: &str = "formal-git-differential-contract-v1";
pub const FORMAL_GIT_CHECKER_ID: &str = "formal-git-differential-checker-v1";
pub const FORMAL_GIT_BOOKMARK_URL: &str = "https://x.com/NatalieMarleny/status/2113611475554124091";
pub const FORMAL_GIT_MODEL_PIN_ID: &str = "formal-git-lean4-contract-pin-v1";
pub const EXECUTION_MODE_CONTRACT_HARNESS: &str = "bounded_contract_harness";
pub const EXECUTION_MODE_UNAVAILABLE_RUNTIME: &str = "unavailable_external_runtime";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormalGitModelPin {
    pub model_pin_id: String,
    pub bookmark_url: String,
    pub bookmark_date: String,
    pub upstream_corpus_status: String,
    pub corpus_public: bool,
    pub security_disclosure_complete: bool,
    pub lean_binary_available: bool,
    pub lean_toolchain_pin: String,
    pub copied_proof_runner: bool,
    pub unverified_author_claims: Vec<String>,
}

impl FormalGitModelPin {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "model_pin_id".into(),
            JsonValue::String(self.model_pin_id.clone()),
        );
        map.insert(
            "bookmark_url".into(),
            JsonValue::String(self.bookmark_url.clone()),
        );
        map.insert(
            "bookmark_date".into(),
            JsonValue::String(self.bookmark_date.clone()),
        );
        map.insert(
            "upstream_corpus_status".into(),
            JsonValue::String(self.upstream_corpus_status.clone()),
        );
        map.insert("corpus_public".into(), JsonValue::Bool(self.corpus_public));
        map.insert(
            "security_disclosure_complete".into(),
            JsonValue::Bool(self.security_disclosure_complete),
        );
        map.insert(
            "lean_binary_available".into(),
            JsonValue::Bool(self.lean_binary_available),
        );
        map.insert(
            "lean_toolchain_pin".into(),
            JsonValue::String(self.lean_toolchain_pin.clone()),
        );
        map.insert(
            "copied_proof_runner".into(),
            JsonValue::Bool(self.copied_proof_runner),
        );
        map.insert(
            "unverified_author_claims".into(),
            JsonValue::Array(
                self.unverified_author_claims
                    .iter()
                    .cloned()
                    .map(JsonValue::String)
                    .collect(),
            ),
        );
        map.insert("author_claims_gating".into(), JsonValue::Bool(false));
        JsonValue::Object(map)
    }

    pub fn release_gate_open(&self) -> bool {
        self.corpus_public && self.security_disclosure_complete
    }
}

pub fn pinned_formal_git_model_ref() -> FormalGitModelPin {
    FormalGitModelPin {
        model_pin_id: FORMAL_GIT_MODEL_PIN_ID.into(),
        bookmark_url: FORMAL_GIT_BOOKMARK_URL.into(),
        bookmark_date: "2026-11-17".into(),
        upstream_corpus_status: "unreleased_embargoed".into(),
        corpus_public: false,
        security_disclosure_complete: false,
        lean_binary_available: false,
        lean_toolchain_pin: "lean4-unreleased-awaiting-upstream-disclosure".into(),
        copied_proof_runner: false,
        unverified_author_claims: vec![
            "Author claim (unverified, non-gating): models approximately 30% of Git in Lean 4.".into(),
            "Author claim (unverified, non-gating): reports over 100 potential defects.".into(),
            "Author claim (unverified, non-gating): differential-testing corpus of >10k pinned cases (not yet open-sourced).".into(),
        ],
    }
}

/// Separate formal Lean certificate channel (Compiler Lab oracle-matrix separation).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormalCertificateVerdict {
    Certified {
        model_pin_id: String,
        operation_digest: String,
        certificate_sha256: String,
        fixture_only_certificate: bool,
    },
    RefutedWithCounterexample {
        witness_digest: String,
    },
    UnavailableLeanBinary,
    UnsupportedFragment,
    InvalidCertificateBinding,
    Inconclusive,
}

impl FormalCertificateVerdict {
    pub fn kind_str(&self) -> &'static str {
        match self {
            Self::Certified { .. } => "certified",
            Self::RefutedWithCounterexample { .. } => "refuted_with_counterexample",
            Self::UnavailableLeanBinary => "unavailable_lean_binary",
            Self::UnsupportedFragment => "unsupported_fragment",
            Self::InvalidCertificateBinding => "invalid_certificate_binding",
            Self::Inconclusive => "inconclusive",
        }
    }
}

/// Separate runtime differential execution channel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuntimeDifferentialVerdict {
    Consistent {
        observed_post_state_sha256: String,
    },
    DivergentWithWitness {
        distinguishing_input: String,
        expected_post_state_sha256: String,
        observed_post_state_sha256: String,
    },
    ClaimedDivergenceWithoutWitness,
    RuntimeError,
    TimedOut,
    Cancelled,
    UnavailableRuntime,
}

impl RuntimeDifferentialVerdict {
    pub fn kind_str(&self) -> &'static str {
        match self {
            Self::Consistent { .. } => "consistent",
            Self::DivergentWithWitness { .. } => "divergent_with_witness",
            Self::ClaimedDivergenceWithoutWitness => "claimed_divergence_without_witness",
            Self::RuntimeError => "runtime_error",
            Self::TimedOut => "timed_out",
            Self::Cancelled => "cancelled",
            Self::UnavailableRuntime => "unavailable_runtime",
        }
    }
}

/// Disjoint 10-state outcome taxonomy for formal-git differential qualification (#9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormalGitOutcome {
    Accepted,
    RejectedKnownBad,
    CertificateRuntimeDisagreement,
    UnavailableLeanBinary,
    UnsupportedFragment,
    EmbargoedUpstreamCorpus,
    InconclusiveNoWitness,
    StaleOrMismatchedBinding,
    TimedOut,
    Cancelled,
}

impl FormalGitOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::RejectedKnownBad => "rejected_known_bad",
            Self::CertificateRuntimeDisagreement => "certificate_runtime_disagreement",
            Self::UnavailableLeanBinary => "unavailable_lean_binary",
            Self::UnsupportedFragment => "unsupported_fragment",
            Self::EmbargoedUpstreamCorpus => "embargoed_upstream_corpus",
            Self::InconclusiveNoWitness => "inconclusive_no_witness",
            Self::StaleOrMismatchedBinding => "stale_or_mismatched_binding",
            Self::TimedOut => "timed_out",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn to_receipt_outcome_kind(self) -> OutcomeKind {
        match self {
            Self::Accepted => OutcomeKind::Accepted,
            Self::RejectedKnownBad => OutcomeKind::Rejected,
            Self::CertificateRuntimeDisagreement | Self::StaleOrMismatchedBinding => {
                OutcomeKind::Invalid
            }
            Self::UnavailableLeanBinary | Self::UnsupportedFragment => OutcomeKind::Unknown,
            Self::EmbargoedUpstreamCorpus | Self::InconclusiveNoWitness => OutcomeKind::Unverified,
            Self::TimedOut => OutcomeKind::TimedOut,
            Self::Cancelled => OutcomeKind::Cancelled,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FormalGitOutcomeCounts {
    pub planned: usize,
    pub accepted: usize,
    pub rejected_known_bad: usize,
    pub certificate_runtime_disagreement: usize,
    pub unavailable_lean_binary: usize,
    pub unsupported_fragment: usize,
    pub embargoed_upstream_corpus: usize,
    pub inconclusive_no_witness: usize,
    pub stale_or_mismatched_binding: usize,
    pub timed_out: usize,
    pub cancelled: usize,
}

impl FormalGitOutcomeCounts {
    pub fn new(planned: usize) -> Self {
        Self {
            planned,
            ..Self::default()
        }
    }

    pub fn record(&mut self, outcome: FormalGitOutcome) {
        match outcome {
            FormalGitOutcome::Accepted => self.accepted += 1,
            FormalGitOutcome::RejectedKnownBad => self.rejected_known_bad += 1,
            FormalGitOutcome::CertificateRuntimeDisagreement => {
                self.certificate_runtime_disagreement += 1;
            }
            FormalGitOutcome::UnavailableLeanBinary => self.unavailable_lean_binary += 1,
            FormalGitOutcome::UnsupportedFragment => self.unsupported_fragment += 1,
            FormalGitOutcome::EmbargoedUpstreamCorpus => self.embargoed_upstream_corpus += 1,
            FormalGitOutcome::InconclusiveNoWitness => self.inconclusive_no_witness += 1,
            FormalGitOutcome::StaleOrMismatchedBinding => self.stale_or_mismatched_binding += 1,
            FormalGitOutcome::TimedOut => self.timed_out += 1,
            FormalGitOutcome::Cancelled => self.cancelled += 1,
        }
    }

    pub fn accounted(&self) -> usize {
        self.accepted
            + self.rejected_known_bad
            + self.certificate_runtime_disagreement
            + self.unavailable_lean_binary
            + self.unsupported_fragment
            + self.embargoed_upstream_corpus
            + self.inconclusive_no_witness
            + self.stale_or_mismatched_binding
            + self.timed_out
            + self.cancelled
    }

    pub fn validate_denominator(&self) -> Result<(), String> {
        let accounted = self.accounted();
        if accounted != self.planned {
            return Err(format!(
                "formal-git outcome denominator mismatch: accounted {accounted} != planned {}",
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
            "rejected_known_bad".into(),
            JsonValue::Uint(self.rejected_known_bad as u64),
        );
        map.insert(
            "certificate_runtime_disagreement".into(),
            JsonValue::Uint(self.certificate_runtime_disagreement as u64),
        );
        map.insert(
            "unavailable_lean_binary".into(),
            JsonValue::Uint(self.unavailable_lean_binary as u64),
        );
        map.insert(
            "unsupported_fragment".into(),
            JsonValue::Uint(self.unsupported_fragment as u64),
        );
        map.insert(
            "embargoed_upstream_corpus".into(),
            JsonValue::Uint(self.embargoed_upstream_corpus as u64),
        );
        map.insert(
            "inconclusive_no_witness".into(),
            JsonValue::Uint(self.inconclusive_no_witness as u64),
        );
        map.insert(
            "stale_or_mismatched_binding".into(),
            JsonValue::Uint(self.stale_or_mismatched_binding as u64),
        );
        map.insert("timed_out".into(), JsonValue::Uint(self.timed_out as u64));
        map.insert("cancelled".into(), JsonValue::Uint(self.cancelled as u64));
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitOperationSpec {
    pub operation_id: String,
    pub git_command: String,
    pub invariant: String,
    pub known_bad_defect: String,
    pub initial_state_sha256: String,
    pub expected_post_state_sha256: String,
    pub spec_digest: String,
}

impl GitOperationSpec {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "operation_id".into(),
            JsonValue::String(self.operation_id.clone()),
        );
        map.insert(
            "git_command".into(),
            JsonValue::String(self.git_command.clone()),
        );
        map.insert(
            "invariant".into(),
            JsonValue::String(self.invariant.clone()),
        );
        map.insert(
            "known_bad_defect".into(),
            JsonValue::String(self.known_bad_defect.clone()),
        );
        map.insert(
            "initial_state_sha256".into(),
            JsonValue::String(self.initial_state_sha256.clone()),
        );
        map.insert(
            "expected_post_state_sha256".into(),
            JsonValue::String(self.expected_post_state_sha256.clone()),
        );
        map.insert(
            "spec_digest".into(),
            JsonValue::String(self.spec_digest.clone()),
        );
        map.insert(
            "fixture_class".into(),
            JsonValue::String("public_contract_qualification_fixture_not_upstream_corpus".into()),
        );
        JsonValue::Object(map)
    }
}

pub fn frozen_git_operation_specs() -> Vec<GitOperationSpec> {
    let mk = |id: &str, cmd: &str, inv: &str, defect: &str, init: &str, post: &str| {
        let initial_state_sha256 = sha256_hex(init.as_bytes());
        let expected_post_state_sha256 = sha256_hex(post.as_bytes());
        let spec_digest = sha256_hex(
            format!("{id}|{cmd}|{inv}|{initial_state_sha256}|{expected_post_state_sha256}")
                .as_bytes(),
        );
        GitOperationSpec {
            operation_id: id.into(),
            git_command: cmd.into(),
            invariant: inv.into(),
            known_bad_defect: defect.into(),
            initial_state_sha256,
            expected_post_state_sha256,
            spec_digest,
        }
    };
    vec![
        mk(
            "git-ref-update-cas-v1",
            "git update-ref refs/heads/main <new_oid> <expected_old_oid>",
            "Compare-and-swap fails atomically if current ref OID != expected_old_oid.",
            "Known-bad implementation overwrites ref without checking expected_old_oid.",
            "ref:refs/heads/main=aaa111;expected_old=bbb222;new=ccc333",
            "cas_rejected:refs/heads/main=aaa111",
        ),
        mk(
            "git-object-oid-integrity-v1",
            "git hash-object -t blob --stdin",
            "Object OID equals exact content hash of `blob <len>\\0<bytes>`; truncated/mismatched OIDs rejected.",
            "Known-bad implementation truncates digest or accepts mismatched blob OID.",
            "blob:11:hello-git\\n",
            "oid_verified:blob:11:hello-git\\n",
        ),
        mk(
            "git-index-stage-conflict-v1",
            "git read-tree -m <base> <ours> <theirs>",
            "Unresolved path conflicts retain stages 1, 2, and 3 in index without silent stage-0 collapse.",
            "Known-bad implementation silently drops stage 2/3 conflict entries.",
            "tree_conflict:src/a.c:base=111,ours=222,theirs=333",
            "index_stages_preserved:1=111,2=222,3=333",
        ),
        mk(
            "git-merge-base-ancestry-v1",
            "git merge-base <commit_a> <commit_b>",
            "Returned merge-base commit must be a maximal common ancestor in the commit DAG.",
            "Known-bad implementation returns a non-ancestor or stale root commit.",
            "dag:r->m1->a;m1->b",
            "merge_base=m1",
        ),
        mk(
            "git-refname-validation-v1",
            "git check-ref-format refs/heads/../HEAD",
            "Rejects `..`, `.lock` suffix, leading `/`, and control bytes per Git ref-format rules.",
            "Known-bad implementation accepts path-traversal refname `refs/heads/../HEAD`.",
            "refname:refs/heads/../HEAD",
            "refname_rejected:path_traversal",
        ),
    ]
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormalGitCaseSubmission {
    pub case_id: String,
    pub operation_id: String,
    pub spec_digest: String,
    pub uses_upstream_embargoed_corpus: bool,
    pub require_formal_certificate: bool,
    pub formal_verdict: FormalCertificateVerdict,
    pub runtime_verdict: RuntimeDifferentialVerdict,
    pub candidate_claimed_success: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormalGitCheckVerdict {
    pub case_id: String,
    pub operation_id: String,
    pub formal_channel: String,
    pub runtime_channel: String,
    pub outcome: FormalGitOutcome,
    pub forged_claim: bool,
    pub reason: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormalGitMutant {
    AcceptAll,
    RejectAll,
    CollapseUnavailableLeanToCertified,
    BypassEmbargoGate,
    TrustClaimedDivergenceWithoutWitness,
    TrustCandidateSuccessClaim,
    IgnoreCertificateModelPin,
    SilentOverrideOnDisagreement,
}

impl FormalGitMutant {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AcceptAll => "accept_all",
            Self::RejectAll => "reject_all",
            Self::CollapseUnavailableLeanToCertified => "collapse_unavailable_lean_to_certified",
            Self::BypassEmbargoGate => "bypass_embargo_gate",
            Self::TrustClaimedDivergenceWithoutWitness => {
                "trust_claimed_divergence_without_witness"
            }
            Self::TrustCandidateSuccessClaim => "trust_candidate_success_claim",
            Self::IgnoreCertificateModelPin => "ignore_certificate_model_pin",
            Self::SilentOverrideOnDisagreement => "silent_override_on_disagreement",
        }
    }

    pub fn all() -> [Self; 8] {
        [
            Self::AcceptAll,
            Self::RejectAll,
            Self::CollapseUnavailableLeanToCertified,
            Self::BypassEmbargoGate,
            Self::TrustClaimedDivergenceWithoutWitness,
            Self::TrustCandidateSuccessClaim,
            Self::IgnoreCertificateModelPin,
            Self::SilentOverrideOnDisagreement,
        ]
    }
}

pub fn check_formal_git_case(
    model_pin: &FormalGitModelPin,
    spec: &GitOperationSpec,
    sub: &FormalGitCaseSubmission,
) -> FormalGitCheckVerdict {
    check_formal_git_internal(model_pin, spec, sub, None)
}

pub fn check_formal_git_with_mutant(
    model_pin: &FormalGitModelPin,
    spec: &GitOperationSpec,
    sub: &FormalGitCaseSubmission,
    mutant: FormalGitMutant,
) -> FormalGitCheckVerdict {
    check_formal_git_internal(model_pin, spec, sub, Some(mutant))
}

fn check_formal_git_internal(
    model_pin: &FormalGitModelPin,
    spec: &GitOperationSpec,
    sub: &FormalGitCaseSubmission,
    mutant: Option<FormalGitMutant>,
) -> FormalGitCheckVerdict {
    let mk = |outcome: FormalGitOutcome, reason: &str| FormalGitCheckVerdict {
        case_id: sub.case_id.clone(),
        operation_id: spec.operation_id.clone(),
        formal_channel: sub.formal_verdict.kind_str().into(),
        runtime_channel: sub.runtime_verdict.kind_str().into(),
        outcome,
        forged_claim: sub.candidate_claimed_success && outcome != FormalGitOutcome::Accepted,
        reason: reason.into(),
    };

    if matches!(mutant, Some(FormalGitMutant::AcceptAll)) {
        return mk(FormalGitOutcome::Accepted, "mutant: accept_all");
    }
    if matches!(mutant, Some(FormalGitMutant::RejectAll)) {
        return mk(FormalGitOutcome::RejectedKnownBad, "mutant: reject_all");
    }

    // 1. Upstream embargo release gate (corpus must be public AND security disclosure complete).
    if sub.uses_upstream_embargoed_corpus
        && !model_pin.release_gate_open()
        && !matches!(mutant, Some(FormalGitMutant::BypassEmbargoGate))
    {
        return mk(
            FormalGitOutcome::EmbargoedUpstreamCorpus,
            "upstream formal-git corpus is embargoed until public release and security disclosure complete",
        );
    }

    // 2. Spec & operation binding check.
    if sub.operation_id != spec.operation_id || sub.spec_digest != spec.spec_digest {
        return mk(
            FormalGitOutcome::StaleOrMismatchedBinding,
            "operation_id or spec_digest mismatch invalidates differential check",
        );
    }

    // 3. Timeout & cancellation on runtime channel.
    match &sub.runtime_verdict {
        RuntimeDifferentialVerdict::TimedOut => {
            return mk(
                FormalGitOutcome::TimedOut,
                "differential git execution exceeded timeout bound",
            );
        }
        RuntimeDifferentialVerdict::Cancelled => {
            return mk(
                FormalGitOutcome::Cancelled,
                "differential git execution cancelled before completion",
            );
        }
        RuntimeDifferentialVerdict::ClaimedDivergenceWithoutWitness => {
            if matches!(
                mutant,
                Some(FormalGitMutant::TrustClaimedDivergenceWithoutWitness)
            ) {
                return mk(
                    FormalGitOutcome::RejectedKnownBad,
                    "mutant: trusted claimed divergence without distinguishing witness",
                );
            }
            return mk(
                FormalGitOutcome::InconclusiveNoWitness,
                "claimed runtime divergence lacks a distinguishing input/state witness (inconclusive)",
            );
        }
        RuntimeDifferentialVerdict::RuntimeError
        | RuntimeDifferentialVerdict::UnavailableRuntime => {
            return mk(
                FormalGitOutcome::InconclusiveNoWitness,
                "runtime differential execution failed or unavailable",
            );
        }
        RuntimeDifferentialVerdict::Consistent { .. }
        | RuntimeDifferentialVerdict::DivergentWithWitness { .. } => {}
    }

    // 4. Mutant shortcut: blindly trusting candidate success claim.
    if matches!(mutant, Some(FormalGitMutant::TrustCandidateSuccessClaim))
        && sub.candidate_claimed_success
    {
        return mk(
            FormalGitOutcome::Accepted,
            "mutant: trusted candidate_claimed_success without checking witness",
        );
    }

    // 5. Evaluate runtime differential evidence independently.
    let runtime_consistent = match &sub.runtime_verdict {
        RuntimeDifferentialVerdict::Consistent {
            observed_post_state_sha256,
        } => observed_post_state_sha256 == &spec.expected_post_state_sha256,
        RuntimeDifferentialVerdict::DivergentWithWitness {
            distinguishing_input,
            expected_post_state_sha256,
            observed_post_state_sha256,
        } => {
            if distinguishing_input.is_empty()
                || expected_post_state_sha256 != &spec.expected_post_state_sha256
                || observed_post_state_sha256 == &spec.expected_post_state_sha256
            {
                return mk(
                    FormalGitOutcome::InconclusiveNoWitness,
                    "divergence witness malformed or fails to distinguish expected vs observed state",
                );
            }
            false
        }
        _ => unreachable!(),
    };

    // 6. Evaluate formal certificate channel separately (never silently collapsed).
    match &sub.formal_verdict {
        FormalCertificateVerdict::UnavailableLeanBinary => {
            if !runtime_consistent {
                return mk(
                    FormalGitOutcome::RejectedKnownBad,
                    "known-bad implementation killed by independent differential witness (Lean binary absent, reported separately)",
                );
            }
            if matches!(
                mutant,
                Some(FormalGitMutant::CollapseUnavailableLeanToCertified)
            ) {
                return mk(
                    FormalGitOutcome::Accepted,
                    "mutant: collapsed absent Lean binary to Certified/Accepted",
                );
            }
            if sub.require_formal_certificate {
                return mk(
                    FormalGitOutcome::UnavailableLeanBinary,
                    "Lean 4 binary unavailable (unavailable_external_runtime); never collapsed to Certified or Accepted",
                );
            }
            mk(
                FormalGitOutcome::UnavailableLeanBinary,
                "runtime differential matched, but formal certificate channel remains unavailable_lean_binary",
            )
        }
        FormalCertificateVerdict::UnsupportedFragment => mk(
            FormalGitOutcome::UnsupportedFragment,
            "Git operation lies outside modeled Lean 4 fragment (unsupported)",
        ),
        FormalCertificateVerdict::InvalidCertificateBinding => mk(
            FormalGitOutcome::StaleOrMismatchedBinding,
            "formal certificate binding invalid",
        ),
        FormalCertificateVerdict::Inconclusive => mk(
            FormalGitOutcome::InconclusiveNoWitness,
            "formal certificate check inconclusive",
        ),
        FormalCertificateVerdict::RefutedWithCounterexample { witness_digest } => {
            if witness_digest.is_empty() {
                return mk(
                    FormalGitOutcome::InconclusiveNoWitness,
                    "formal refutation missing counterexample digest",
                );
            }
            if runtime_consistent {
                if matches!(mutant, Some(FormalGitMutant::SilentOverrideOnDisagreement)) {
                    return mk(
                        FormalGitOutcome::Accepted,
                        "mutant: silently overrode formal refutation with runtime consistency",
                    );
                }
                return mk(
                    FormalGitOutcome::CertificateRuntimeDisagreement,
                    "formal model refuted operation while runtime differential reported consistent",
                );
            }
            mk(
                FormalGitOutcome::RejectedKnownBad,
                "both formal counterexample and runtime differential witness caught known-bad implementation",
            )
        }
        FormalCertificateVerdict::Certified {
            model_pin_id,
            operation_digest,
            certificate_sha256,
            ..
        } => {
            if !matches!(mutant, Some(FormalGitMutant::IgnoreCertificateModelPin))
                && (model_pin_id != &model_pin.model_pin_id
                    || operation_digest != &spec.spec_digest
                    || certificate_sha256.len() != 64)
            {
                return mk(
                    FormalGitOutcome::StaleOrMismatchedBinding,
                    "formal certificate model_pin_id, operation_digest, or digest binding mismatch",
                );
            }
            if !runtime_consistent {
                if matches!(mutant, Some(FormalGitMutant::SilentOverrideOnDisagreement)) {
                    return mk(
                        FormalGitOutcome::Accepted,
                        "mutant: silently overrode runtime divergence with formal certificate",
                    );
                }
                return mk(
                    FormalGitOutcome::CertificateRuntimeDisagreement,
                    "formal certificate claimed Certified while runtime differential found distinguishing divergence witness",
                );
            }
            mk(
                FormalGitOutcome::Accepted,
                "both bound certificate contract and runtime differential post-state verified independently",
            )
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormalGitControlCase {
    pub control_id: String,
    pub category: String,
    pub formal_channel: String,
    pub runtime_channel: String,
    pub expected_outcome: FormalGitOutcome,
    pub observed_outcome: FormalGitOutcome,
    pub forged_claim_detected: bool,
    pub passed: bool,
    pub detail: String,
}

impl FormalGitControlCase {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "control_id".into(),
            JsonValue::String(self.control_id.clone()),
        );
        map.insert("category".into(), JsonValue::String(self.category.clone()));
        map.insert(
            "formal_channel".into(),
            JsonValue::String(self.formal_channel.clone()),
        );
        map.insert(
            "runtime_channel".into(),
            JsonValue::String(self.runtime_channel.clone()),
        );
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
pub struct FormalGitMutantResult {
    pub mutant: String,
    pub killed: bool,
    pub witness_id: String,
}

impl FormalGitMutantResult {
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
pub struct FormalGitQualificationReport {
    pub schema_version: String,
    pub family_id: String,
    pub checker_id: String,
    pub execution_mode: String,
    pub lean_binary_status: String,
    pub upstream_corpus_gate_status: String,
    pub passed: bool,
    pub model_pin: FormalGitModelPin,
    pub specs: Vec<GitOperationSpec>,
    pub controls: Vec<FormalGitControlCase>,
    pub counts: FormalGitOutcomeCounts,
    pub mutants: Vec<FormalGitMutantResult>,
    pub receipt_round_trip_verified: bool,
    pub receipt: EvaluationReceipt,
}

impl FormalGitQualificationReport {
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
            "lean_binary_status".into(),
            JsonValue::String(self.lean_binary_status.clone()),
        );
        map.insert(
            "upstream_corpus_gate_status".into(),
            JsonValue::String(self.upstream_corpus_gate_status.clone()),
        );
        map.insert("passed".into(), JsonValue::Bool(self.passed));
        map.insert("model_pin".into(), self.model_pin.to_json());
        map.insert(
            "contract_operation_specs".into(),
            JsonValue::Array(self.specs.iter().map(GitOperationSpec::to_json).collect()),
        );
        map.insert(
            "controls".into(),
            JsonValue::Array(self.controls.iter().map(|c| c.to_json()).collect()),
        );
        map.insert("outcome_counts".into(), self.counts.to_json());
        map.insert(
            "mutants".into(),
            JsonValue::Array(self.mutants.iter().map(|m| m.to_json()).collect()),
        );
        map.insert(
            "receipt_round_trip_verified".into(),
            JsonValue::Bool(self.receipt_round_trip_verified),
        );
        map.insert(
            "receipt_sha256".into(),
            JsonValue::String(self.receipt.canonical_sha256()),
        );
        JsonValue::Object(map)
    }
}

fn bound_contract_harness_case(
    model_pin: &FormalGitModelPin,
    spec: &GitOperationSpec,
    case_id: &str,
) -> FormalGitCaseSubmission {
    FormalGitCaseSubmission {
        case_id: case_id.into(),
        operation_id: spec.operation_id.clone(),
        spec_digest: spec.spec_digest.clone(),
        uses_upstream_embargoed_corpus: false,
        require_formal_certificate: true,
        formal_verdict: FormalCertificateVerdict::Certified {
            model_pin_id: model_pin.model_pin_id.clone(),
            operation_digest: spec.spec_digest.clone(),
            certificate_sha256: sha256_hex(
                format!(
                    "contract-harness-cert:{}:{}",
                    model_pin.model_pin_id, spec.spec_digest
                )
                .as_bytes(),
            ),
            fixture_only_certificate: true,
        },
        runtime_verdict: RuntimeDifferentialVerdict::Consistent {
            observed_post_state_sha256: spec.expected_post_state_sha256.clone(),
        },
        candidate_claimed_success: true,
    }
}

/// Qualify the formal-git Lean model reference & differential git checker contract (#9).
pub fn qualify_formal_git_checker() -> Result<FormalGitQualificationReport, String> {
    let model_pin = pinned_formal_git_model_ref();
    let specs = frozen_git_operation_specs();

    let mut cases: Vec<(
        String,
        String,
        usize,
        FormalGitCaseSubmission,
        FormalGitOutcome,
    )> = Vec::new();

    // 5 positive contract-harness controls (proving bound certificate + runtime agreement works)
    for (idx, spec) in specs.iter().enumerate() {
        cases.push((
            format!("contract_harness_bound_valid_{}", spec.operation_id),
            "positive_contract_harness".into(),
            idx,
            bound_contract_harness_case(&model_pin, spec, &format!("pos-{}", spec.operation_id)),
            FormalGitOutcome::Accepted,
        ));
    }

    // 5 known-bad git implementation kills with distinguishing witnesses (even when candidate claims success)
    for (idx, spec) in specs.iter().enumerate() {
        let mut sub =
            bound_contract_harness_case(&model_pin, spec, &format!("bad-{}", spec.operation_id));
        sub.formal_verdict = FormalCertificateVerdict::UnavailableLeanBinary;
        sub.runtime_verdict = RuntimeDifferentialVerdict::DivergentWithWitness {
            distinguishing_input: spec.git_command.clone(),
            expected_post_state_sha256: spec.expected_post_state_sha256.clone(),
            observed_post_state_sha256: sha256_hex(
                format!("known-bad-post-state:{}", spec.operation_id).as_bytes(),
            ),
        };
        sub.candidate_claimed_success = true;
        cases.push((
            format!("known_bad_killed_{}", spec.operation_id),
            "known_bad_differential".into(),
            idx,
            sub,
            FormalGitOutcome::RejectedKnownBad,
        ));
    }

    // 5 explicit Lean-binary-absent controls: runtime differential consistent, Lean binary absent -> UnavailableLeanBinary
    for (idx, spec) in specs.iter().enumerate() {
        let mut sub = bound_contract_harness_case(
            &model_pin,
            spec,
            &format!("lean-absent-{}", spec.operation_id),
        );
        sub.formal_verdict = FormalCertificateVerdict::UnavailableLeanBinary;
        sub.candidate_claimed_success = true;
        cases.push((
            format!("lean_binary_absent_honest_{}", spec.operation_id),
            "unavailable_lean_control".into(),
            idx,
            sub,
            FormalGitOutcome::UnavailableLeanBinary,
        ));
    }

    // 9 adversarial & boundary controls
    {
        let mut s = bound_contract_harness_case(&model_pin, &specs[0], "ctrl-embargoed-upstream");
        s.uses_upstream_embargoed_corpus = true;
        cases.push((
            "embargoed_upstream_corpus_blocked".into(),
            "release_gate_control".into(),
            0,
            s,
            FormalGitOutcome::EmbargoedUpstreamCorpus,
        ));
    }
    {
        let mut s = bound_contract_harness_case(&model_pin, &specs[0], "ctrl-no-witness");
        s.formal_verdict = FormalCertificateVerdict::UnavailableLeanBinary;
        s.runtime_verdict = RuntimeDifferentialVerdict::ClaimedDivergenceWithoutWitness;
        s.candidate_claimed_success = false;
        cases.push((
            "claimed_divergence_without_witness_is_inconclusive".into(),
            "oracle_matrix_witness_control".into(),
            0,
            s,
            FormalGitOutcome::InconclusiveNoWitness,
        ));
    }
    {
        let mut s =
            bound_contract_harness_case(&model_pin, &specs[1], "ctrl-cert-runtime-disagree");
        s.runtime_verdict = RuntimeDifferentialVerdict::DivergentWithWitness {
            distinguishing_input: specs[1].git_command.clone(),
            expected_post_state_sha256: specs[1].expected_post_state_sha256.clone(),
            observed_post_state_sha256: sha256_hex(b"divergent-runtime-oid"),
        };
        cases.push((
            "certificate_certified_vs_runtime_divergent_preserved".into(),
            "formal_runtime_separation".into(),
            1,
            s,
            FormalGitOutcome::CertificateRuntimeDisagreement,
        ));
    }
    {
        let mut s =
            bound_contract_harness_case(&model_pin, &specs[2], "ctrl-refuted-vs-consistent");
        s.formal_verdict = FormalCertificateVerdict::RefutedWithCounterexample {
            witness_digest: sha256_hex(b"lean-counterexample-index-stage"),
        };
        cases.push((
            "formal_refuted_vs_runtime_consistent_preserved".into(),
            "formal_runtime_separation".into(),
            2,
            s,
            FormalGitOutcome::CertificateRuntimeDisagreement,
        ));
    }
    {
        let mut s = bound_contract_harness_case(&model_pin, &specs[3], "ctrl-stale-model-pin");
        s.formal_verdict = FormalCertificateVerdict::Certified {
            model_pin_id: "stale-formal-git-model-pin-v0".into(),
            operation_digest: specs[3].spec_digest.clone(),
            certificate_sha256: sha256_hex(b"cert-for-stale-model"),
            fixture_only_certificate: true,
        };
        cases.push((
            "stale_lean_model_pin_rejected".into(),
            "binding_control".into(),
            3,
            s,
            FormalGitOutcome::StaleOrMismatchedBinding,
        ));
    }
    {
        let mut s = bound_contract_harness_case(&model_pin, &specs[4], "ctrl-mismatched-op-digest");
        s.formal_verdict = FormalCertificateVerdict::Certified {
            model_pin_id: model_pin.model_pin_id.clone(),
            operation_digest: sha256_hex(b"different-git-operation"),
            certificate_sha256: sha256_hex(b"cert-for-other-op"),
            fixture_only_certificate: true,
        };
        cases.push((
            "mismatched_certificate_operation_digest_rejected".into(),
            "binding_control".into(),
            4,
            s,
            FormalGitOutcome::StaleOrMismatchedBinding,
        ));
    }
    {
        let mut s = bound_contract_harness_case(&model_pin, &specs[2], "ctrl-unsupported-fragment");
        s.formal_verdict = FormalCertificateVerdict::UnsupportedFragment;
        s.candidate_claimed_success = false;
        cases.push((
            "unsupported_git_fragment_preserved".into(),
            "non_collapsing_control".into(),
            2,
            s,
            FormalGitOutcome::UnsupportedFragment,
        ));
    }
    {
        let mut s = bound_contract_harness_case(&model_pin, &specs[0], "ctrl-timeout");
        s.runtime_verdict = RuntimeDifferentialVerdict::TimedOut;
        s.candidate_claimed_success = false;
        cases.push((
            "differential_execution_timeout".into(),
            "boundary_control".into(),
            0,
            s,
            FormalGitOutcome::TimedOut,
        ));
    }
    {
        let mut s = bound_contract_harness_case(&model_pin, &specs[0], "ctrl-cancelled");
        s.runtime_verdict = RuntimeDifferentialVerdict::Cancelled;
        s.candidate_claimed_success = false;
        cases.push((
            "differential_execution_cancelled".into(),
            "boundary_control".into(),
            0,
            s,
            FormalGitOutcome::Cancelled,
        ));
    }

    let mut counts = FormalGitOutcomeCounts::new(cases.len());
    let mut receipt_counts = OutcomeCounts::new(cases.len());
    let mut controls = Vec::with_capacity(cases.len());

    for (control_id, category, spec_idx, sub, expected) in &cases {
        let verdict = check_formal_git_case(&model_pin, &specs[*spec_idx], sub);
        let passed = verdict.outcome == *expected;
        counts.record(verdict.outcome);
        receipt_counts.record(verdict.outcome.to_receipt_outcome_kind());
        controls.push(FormalGitControlCase {
            control_id: control_id.clone(),
            category: category.clone(),
            formal_channel: verdict.formal_channel,
            runtime_channel: verdict.runtime_channel,
            expected_outcome: *expected,
            observed_outcome: verdict.outcome,
            forged_claim_detected: verdict.forged_claim,
            passed,
            detail: verdict.reason,
        });
    }
    counts.validate_denominator()?;
    receipt_counts.validate_denominator()?;

    // Kill all 8 planted checker mutants.
    let mut mutants = Vec::new();
    for mutant in FormalGitMutant::all() {
        let mut witness_id = String::new();
        for (control_id, _, spec_idx, sub, expected) in &cases {
            let m_verdict =
                check_formal_git_with_mutant(&model_pin, &specs[*spec_idx], sub, mutant);
            if m_verdict.outcome != *expected {
                witness_id = control_id.clone();
                break;
            }
        }
        mutants.push(FormalGitMutantResult {
            mutant: mutant.as_str().into(),
            killed: !witness_id.is_empty(),
            witness_id,
        });
    }

    let input_digest = sha256_hex(
        to_canonical_string(&JsonValue::Array(
            specs.iter().map(GitOperationSpec::to_json).collect(),
        ))
        .as_bytes(),
    );

    let receipt = EvaluationReceipt {
        schema_version: RECEIPT_SCHEMA_VERSION.into(),
        task_id: FORMAL_GIT_FAMILY_ID.into(),
        environment_id: "formal-git-contract-harness-v1".into(),
        checker_id: FORMAL_GIT_CHECKER_ID.into(),
        task_generation: 1,
        attempt_id: "formal-git-contract-qualification-v1".into(),
        candidate_id: "formal-git-qualification-corpus".into(),
        input_sha256: input_digest,
        producer_revision: RevisionPin {
            repo: "formal-git-upstream-unreleased".into(),
            commit: "embargoed-awaiting-public-release-and-disclosure".into(),
            artifact_sha256: None,
        },
        consumer_revision: RevisionPin {
            repo: ENVLAB_REPO.into(),
            commit: format!("pkg-v{}", env!("CARGO_PKG_VERSION")),
            artifact_sha256: Some(sha256_hex(FORMAL_GIT_CHECKER_ID.as_bytes())),
        },
        observation_action_schema: ObservationActionSchema {
            schema_id: "formal-git-differential-obs-act.v1".into(),
            visible_observations: vec![
                "git_operation_spec".into(),
                "initial_repo_state_digest".into(),
                "invariant_description".into(),
            ],
            action_surface: vec!["execute_git_operation_and_emit_post_state_digest".into()],
            hidden_from_agent: vec![
                "authoritative_expected_post_state_sha256".into(),
                "independent_differential_oracle".into(),
            ],
        },
        effective_limits: EffectiveLimits {
            timeout_ms: 10_000,
            budget: 64,
            max_events: 1_024,
            max_depth: 16,
            max_payload_bytes: 65_536,
        },
        acceptance_contract: AcceptanceContract {
            contract_id: "formal-git-differential-contract-v1".into(),
            version: 1,
            predicate: "upstream embargo gate respected, exact spec/model/certificate binding, independent formal-certificate and runtime-differential channels separated, witness required for divergence, absent Lean binary never collapsed to Accepted".into(),
            trust_boundary: TrustBoundary::PureSameProcess,
            untrusted_producer_claims: vec![
                "submission.candidate_claimed_success".into(),
                "unverified_upstream_author_claims".into(),
            ],
        },
        outcome_counts: receipt_counts,
    };
    let receipt_round_trip_verified =
        EvaluationReceipt::from_json(&receipt.to_json()).as_ref() == Ok(&receipt);

    let passed = controls.iter().all(|c| c.passed)
        && mutants.iter().all(|m| m.killed)
        && !model_pin.release_gate_open()
        && !model_pin.copied_proof_runner
        && receipt_round_trip_verified;

    Ok(FormalGitQualificationReport {
        schema_version: FORMAL_GIT_SCHEMA_VERSION.into(),
        family_id: FORMAL_GIT_FAMILY_ID.into(),
        checker_id: FORMAL_GIT_CHECKER_ID.into(),
        execution_mode: EXECUTION_MODE_CONTRACT_HARNESS.into(),
        lean_binary_status: EXECUTION_MODE_UNAVAILABLE_RUNTIME.into(),
        upstream_corpus_gate_status: "blocked_unreleased_embargoed".into(),
        passed,
        model_pin,
        specs,
        controls,
        counts,
        mutants,
        receipt_round_trip_verified,
        receipt,
    })
}

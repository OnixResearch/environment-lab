# Design: Formal-Git Lean Model & Differential Git Checker Contract (`#9`)

## Pure-Rust Core (`src/formal_git.rs`)

Zero external dependencies, `unsafe_code = "forbid"`, zero proof runner copied, zero external process/Lean binary execution:

1. **Pinned Formal-Git Model Reference & Embargo Gate (`FormalGitModelPin`)**:
   - Captures bookmark provenance (`https://x.com/NatalieMarleny/status/2113611475554124091`), explicit `unverified_author_claims` (non-gating), `corpus_public = false`, `security_disclosure_complete = false`, `lean_binary_available = false`, and `lean_toolchain_pin = "unreleased-awaiting-upstream-disclosure"`.
   - `check_upstream_release_gate()` refuses upstream corpus consumption unless `corpus_public && security_disclosure_complete` (returning `FormalGitOutcome::EmbargoedUpstreamCorpus`).

2. **Separated Formal Certificate vs. Runtime Differential Channels**:
   - `FormalCertificateVerdict`:
     - `Certified { model_pin, operation_digest, certificate_sha256 }`
     - `RefutedWithCounterexample { witness_digest }`
     - `UnavailableLeanBinary`
     - `UnsupportedFragment`
     - `InvalidCertificateBinding`
     - `Inconclusive`
   - `RuntimeDifferentialVerdict`:
     - `Consistent { observed_post_state_sha256 }`
     - `DivergentWithWitness { distinguishing_input, expected_digest, observed_digest }`
     - `ClaimedDivergenceWithoutWitness`
     - `RuntimeError`
     - `TimedOut`
     - `Cancelled`
     - `UnavailableRuntime`
   - Disjoint 10-state `FormalGitOutcome` taxonomy conserving exact denominators and mapping losslessly into `environment-lab.receipt.v2` `OutcomeCounts`:
     - `Accepted` -> `OutcomeKind::Accepted`
     - `RejectedKnownBad` -> `OutcomeKind::Rejected`
     - `CertificateRuntimeDisagreement` -> `OutcomeKind::Invalid`
     - `UnavailableLeanBinary` -> `OutcomeKind::Unknown`
     - `UnsupportedFragment` -> `OutcomeKind::Unknown`
     - `EmbargoedUpstreamCorpus` -> `OutcomeKind::Unverified`
     - `InconclusiveNoWitness` -> `OutcomeKind::Unverified`
     - `StaleOrMismatchedBinding` -> `OutcomeKind::Invalid`
     - `TimedOut` -> `OutcomeKind::TimedOut`
     - `Cancelled` -> `OutcomeKind::Cancelled`

3. **Frozen Synthetic Git-Operation Contract Specs (`frozen_git_operation_specs`)**:
   - Five owned contract-qualification specs (explicitly tagged `public_contract_qualification_fixture`, distinct from unreleased upstream corpus):
     1. `git-ref-update-cas-v1` (atomic `update-ref` compare-and-swap precondition)
     2. `git-object-oid-integrity-v1` (content-addressed object SHA-256 OID integrity)
     3. `git-index-stage-conflict-v1` (merge conflict stage 1/2/3 preservation)
     4. `git-merge-base-ancestry-v1` (DAG common-ancestor invariant)
     5. `git-refname-validation-v1` (`check-ref-format` traversal & `.lock` rejection)

4. **Independent Differential Checker (`check_formal_git_case`) & Qualification (`qualify_formal_git_checker`)**:
   - Enforces embargo gate if `uses_upstream_embargoed_corpus == true`.
   - Enforces exact spec/model/operation/certificate digest bindings (`StaleOrMismatchedBinding`).
   - Evaluates formal certificate channel AND runtime differential channel independently:
     - When Lean binary is absent (`UnavailableLeanBinary`) and formal verification is required -> returns `UnavailableLeanBinary` (`OutcomeKind::Unknown`, NEVER `Accepted` or `0`!).
     - When formal verdict is `UnsupportedFragment` -> returns `UnsupportedFragment` (`OutcomeKind::Unknown`).
     - When runtime claims divergence with no distinguishing witness -> returns `InconclusiveNoWitness` (`OutcomeKind::Unverified`).
     - When formal certificate says `Certified` while runtime says `DivergentWithWitness` (or vice versa) -> preserves `CertificateRuntimeDisagreement` (`OutcomeKind::Invalid`).
     - When candidate post-state diverges from pinned reference with a distinguishing witness -> returns `RejectedKnownBad` (setting `forged_claim = true` when candidate claimed success).
     - Accepts (`Accepted`) ONLY when both runtime differential post-state matches pinned reference AND formal certificate is valid and bound to the exact model pin and operation digest (or in explicitly labeled `runtime_differential_only_with_unavailable_lean` reporting where formal channel remains explicitly `UnavailableLeanBinary`!).
   - Verifies 5 contract-harness positive controls, 5 known-bad implementation kills, 5 explicit Lean-unavailable honest-reporting controls, and 9 adversarial/boundary controls, plus `8/8` killed checker mutants (`AcceptAll`, `RejectAll`, `CollapseUnavailableLeanToCertified`, `BypassEmbargoGate`, `TrustClaimedDivergenceWithoutWitness`, `TrustCandidateSuccessClaim`, `IgnoreCertificateModelPin`, `SilentOverrideOnDisagreement`).

## Imperative CLI Shell (`src/main.rs`)

Adds:
```sh
environment-lab qualify-formal-git --out NEW_DIRECTORY
```
Publishes byte-identical `qualification.json`, `receipt.json`, `summary.md`, and empty `COMPLETE` marker last into a fresh directory.

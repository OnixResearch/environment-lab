# Environment Lab Formal-Git Lean Model & Differential Checker Contract (`#9`)

- Overall status: **PASSED**
- Execution mode: `bounded_contract_harness` | Lean 4 binary: `unavailable_external_runtime` | Upstream corpus gate: `blocked_unreleased_embargoed` (`corpus_public = false`, `security_disclosure_complete = false`, `copied_proof_runner = false`)
- Outcome counts (`planned = 24`): `accepted = 5`, `rejected_known_bad = 5`, `certificate_runtime_disagreement = 2`, `unavailable_lean_binary = 5`, `unsupported_fragment = 1`, `embargoed_upstream_corpus = 1`, `inconclusive_no_witness = 1`, `stale_or_mismatched_binding = 2`, `timed_out = 1`, `cancelled = 1`
- Mutants killed: `8/8` | Receipt round-trip (`environment-lab.receipt.v2`): `true`

## Controls (24/24)

| Control | Category | Formal channel | Runtime channel | Expected | Observed | Status |
| --- | --- | --- | --- | --- | --- | --- |
| `contract_harness_bound_valid_git-ref-update-cas-v1` | `positive_contract_harness` | `certified` | `consistent` | `accepted` | `accepted` | pass |
| `contract_harness_bound_valid_git-object-oid-integrity-v1` | `positive_contract_harness` | `certified` | `consistent` | `accepted` | `accepted` | pass |
| `contract_harness_bound_valid_git-index-stage-conflict-v1` | `positive_contract_harness` | `certified` | `consistent` | `accepted` | `accepted` | pass |
| `contract_harness_bound_valid_git-merge-base-ancestry-v1` | `positive_contract_harness` | `certified` | `consistent` | `accepted` | `accepted` | pass |
| `contract_harness_bound_valid_git-refname-validation-v1` | `positive_contract_harness` | `certified` | `consistent` | `accepted` | `accepted` | pass |
| `known_bad_killed_git-ref-update-cas-v1` | `known_bad_differential` | `unavailable_lean_binary` | `divergent_with_witness` | `rejected_known_bad` | `rejected_known_bad` | pass |
| `known_bad_killed_git-object-oid-integrity-v1` | `known_bad_differential` | `unavailable_lean_binary` | `divergent_with_witness` | `rejected_known_bad` | `rejected_known_bad` | pass |
| `known_bad_killed_git-index-stage-conflict-v1` | `known_bad_differential` | `unavailable_lean_binary` | `divergent_with_witness` | `rejected_known_bad` | `rejected_known_bad` | pass |
| `known_bad_killed_git-merge-base-ancestry-v1` | `known_bad_differential` | `unavailable_lean_binary` | `divergent_with_witness` | `rejected_known_bad` | `rejected_known_bad` | pass |
| `known_bad_killed_git-refname-validation-v1` | `known_bad_differential` | `unavailable_lean_binary` | `divergent_with_witness` | `rejected_known_bad` | `rejected_known_bad` | pass |
| `lean_binary_absent_honest_git-ref-update-cas-v1` | `unavailable_lean_control` | `unavailable_lean_binary` | `consistent` | `unavailable_lean_binary` | `unavailable_lean_binary` | pass |
| `lean_binary_absent_honest_git-object-oid-integrity-v1` | `unavailable_lean_control` | `unavailable_lean_binary` | `consistent` | `unavailable_lean_binary` | `unavailable_lean_binary` | pass |
| `lean_binary_absent_honest_git-index-stage-conflict-v1` | `unavailable_lean_control` | `unavailable_lean_binary` | `consistent` | `unavailable_lean_binary` | `unavailable_lean_binary` | pass |
| `lean_binary_absent_honest_git-merge-base-ancestry-v1` | `unavailable_lean_control` | `unavailable_lean_binary` | `consistent` | `unavailable_lean_binary` | `unavailable_lean_binary` | pass |
| `lean_binary_absent_honest_git-refname-validation-v1` | `unavailable_lean_control` | `unavailable_lean_binary` | `consistent` | `unavailable_lean_binary` | `unavailable_lean_binary` | pass |
| `embargoed_upstream_corpus_blocked` | `release_gate_control` | `certified` | `consistent` | `embargoed_upstream_corpus` | `embargoed_upstream_corpus` | pass |
| `claimed_divergence_without_witness_is_inconclusive` | `oracle_matrix_witness_control` | `unavailable_lean_binary` | `claimed_divergence_without_witness` | `inconclusive_no_witness` | `inconclusive_no_witness` | pass |
| `certificate_certified_vs_runtime_divergent_preserved` | `formal_runtime_separation` | `certified` | `divergent_with_witness` | `certificate_runtime_disagreement` | `certificate_runtime_disagreement` | pass |
| `formal_refuted_vs_runtime_consistent_preserved` | `formal_runtime_separation` | `refuted_with_counterexample` | `consistent` | `certificate_runtime_disagreement` | `certificate_runtime_disagreement` | pass |
| `stale_lean_model_pin_rejected` | `binding_control` | `certified` | `consistent` | `stale_or_mismatched_binding` | `stale_or_mismatched_binding` | pass |
| `mismatched_certificate_operation_digest_rejected` | `binding_control` | `certified` | `consistent` | `stale_or_mismatched_binding` | `stale_or_mismatched_binding` | pass |
| `unsupported_git_fragment_preserved` | `non_collapsing_control` | `unsupported_fragment` | `consistent` | `unsupported_fragment` | `unsupported_fragment` | pass |
| `differential_execution_timeout` | `boundary_control` | `certified` | `timed_out` | `timed_out` | `timed_out` | pass |
| `differential_execution_cancelled` | `boundary_control` | `certified` | `cancelled` | `cancelled` | `cancelled` | pass |

## Checker Mutants (8/8 killed)

| Mutant | Killed | Detecting witness |
| --- | --- | --- |
| `accept_all` | killed | `known_bad_killed_git-ref-update-cas-v1` |
| `reject_all` | killed | `contract_harness_bound_valid_git-ref-update-cas-v1` |
| `collapse_unavailable_lean_to_certified` | killed | `lean_binary_absent_honest_git-ref-update-cas-v1` |
| `bypass_embargo_gate` | killed | `embargoed_upstream_corpus_blocked` |
| `trust_claimed_divergence_without_witness` | killed | `claimed_divergence_without_witness_is_inconclusive` |
| `trust_candidate_success_claim` | killed | `known_bad_killed_git-ref-update-cas-v1` |
| `ignore_certificate_model_pin` | killed | `stale_lean_model_pin_rejected` |
| `silent_override_on_disagreement` | killed | `certificate_certified_vs_runtime_divergent_preserved` |

## Release Gate & Ownership Honesty

- Bookmark reference (`https://x.com/NatalieMarleny/status/2113611475554124091`): all upstream claims (~30% Git in Lean 4, >100 defects, >10k cases) remain unverified non-gating author claims.
- Upstream corpus ingestion is strictly blocked until both `corpus_public == true` and `security_disclosure_complete == true`.
- Zero proof runner is copied into Environment Lab; absent Lean 4 binaries emit `unavailable_lean_binary` (`OutcomeKind::Unknown`) and NEVER collapse to `accepted` or `0`.


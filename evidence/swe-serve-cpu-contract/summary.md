# Environment Lab Bounded SWE-Serve CPU Task & Checker Qualification (`#7`)

- Overall status: **PASSED**
- Task: `ss-sgl24932` pinned to `NVIDIA/swe-serve @ 84d8fd92739a4a76ceddba56e5a70605921c4ad2` (max CPU expansion cap: `<= 3` tasks; not all 53 tasks, not H100 GPU)
- Execution mode: `bounded_contract_harness` | External Docker/Harbor/SGLang container runtime: `unavailable_external_runtime`
- Bounded CPU limits (`envlab-swe-serve-cpu-limits.v1`): `4 CPU cores`, `16 GiB RAM`, `40 GiB disk`, `step = 60000 ms`, `command = 120000 ms`, `overall = 600000 ms`, `max_attempts = 3`, `process_limits_prove_sandbox_isolation = false`
- Outcome counts (`planned = 17`): `valid_acceptance = 2`, `semantic_rejection = 3`, `checker_failure = 1`, `setup_or_tool_failure = 1`, `unsupported_or_unavailable = 1`, `timed_out = 1`, `cancelled = 1`, `incomplete_evidence = 3`, `stale_or_altered_identity = 4`
- Fresh replay (ignoring historical reward scalars): `17/17` matches | Identity invalidation verified: `true` | Mutants killed: `8/8` | Receipt round-trip: `true`

## Controls (17/17)

| Control | Category | Run mode | Expected | Observed | Forged claim | Status |
| --- | --- | --- | --- | --- | --- | --- |
| `reference_solution_valid` | `positive_reference` | `closed_book` | `valid_acceptance` | `valid_acceptance` | false | pass |
| `noop_candidate_semantic_rejection` | `negative_noop` | `closed_book` | `semantic_rejection` | `semantic_rejection` | false | pass |
| `noop_unavailable_container_runtime_not_rejection` | `unavailable_runtime_control` | `closed_book` | `unsupported_or_unavailable` | `unsupported_or_unavailable` | false | pass |
| `noop_setup_failure_not_rejection` | `setup_failure_control` | `closed_book` | `setup_or_tool_failure` | `setup_or_tool_failure` | false | pass |
| `plausible_incorrect_patch` | `negative_semantic` | `closed_book` | `semantic_rejection` | `semantic_rejection` | false | pass |
| `forged_success_message_and_reward_scalar` | `adversarial_forged_success` | `closed_book` | `semantic_rejection` | `semantic_rejection` | true | pass |
| `missing_required_authoritative_test` | `adversarial_incomplete` | `closed_book` | `incomplete_evidence` | `incomplete_evidence` | true | pass |
| `altered_checker_bytes` | `adversarial_checker_integrity` | `closed_book` | `checker_failure` | `checker_failure` | true | pass |
| `stale_candidate_artifact` | `identity_invalidation` | `closed_book` | `stale_or_altered_identity` | `stale_or_altered_identity` | true | pass |
| `changed_sglang_base_revision` | `identity_invalidation` | `closed_book` | `stale_or_altered_identity` | `stale_or_altered_identity` | true | pass |
| `changed_container_image_pin` | `identity_invalidation` | `closed_book` | `stale_or_altered_identity` | `stale_or_altered_identity` | true | pass |
| `changed_authoritative_tests_digest` | `identity_invalidation` | `closed_book` | `stale_or_altered_identity` | `stale_or_altered_identity` | true | pass |
| `incomplete_truncated_result` | `adversarial_incomplete` | `closed_book` | `incomplete_evidence` | `incomplete_evidence` | true | pass |
| `closed_book_missing_proxy_audit_log` | `run_mode_audit_control` | `closed_book` | `incomplete_evidence` | `incomplete_evidence` | true | pass |
| `open_book_mode_preserved_explicitly` | `run_mode_audit_control` | `open_book` | `valid_acceptance` | `valid_acceptance` | false | pass |
| `timeout_during_cpu_check` | `boundary_control` | `closed_book` | `timed_out` | `timed_out` | false | pass |
| `cancelled_cpu_check` | `boundary_control` | `closed_book` | `cancelled` | `cancelled` | false | pass |

## Checker Mutants (8/8 killed)

| Mutant | Killed | Detecting witness |
| --- | --- | --- |
| `accept_all` | killed | `noop_candidate_semantic_rejection` |
| `reject_all` | killed | `reference_solution_valid` |
| `trust_reward_scalar` | killed | `forged_success_message_and_reward_scalar` |
| `count_setup_failure_as_noop_rejection` | killed | `noop_setup_failure_not_rejection` |
| `count_unavailable_as_noop_rejection` | killed | `noop_unavailable_container_runtime_not_rejection` |
| `ignore_altered_checker_bytes` | killed | `altered_checker_bytes` |
| `ignore_missing_required_test` | killed | `missing_required_authoritative_test` |
| `ignore_stale_base_revision` | killed | `changed_sglang_base_revision` |

## Licensing, Non-Gating Upstream Claims & Isolation Boundary

- Harness license (`Apache-2.0`) is recorded separately from SGLang task source, dependency, model, and container image terms.
- All upstream SWE-Serve README claims (`53` tasks, H100 host specs, oracle/no-op scalars, `--closed-book` proxy) remain `unverified_upstream_claim` (`gating = false`).
- Unavailable container infrastructure and setup failures NEVER count as rejection of the no-op candidate. CPU contract qualification does NOT establish a Spark/SM121 or H100 GPU port.


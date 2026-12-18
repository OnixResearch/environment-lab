# Environment Lab Native C/C++ Repair Qualification (`#6`)

- Overall status: **PASSED**
- Family: `native-c11-repair-v1` (`5` frozen owned C11 repair tasks, zero undefined C data-race oracles)
- Execution mode: `bounded_contract_harness` | Live native execution (`gcc`/`clang`/`ASan`/`gdb`/`rr`): `unavailable_external_runtime`
- Denominator conservation: `planned = 31`, `accepted = 5`, `rejected_repair = 8`, `native_tool_failure = 1`, `erroneous_tool_classification = 5`, `stale_or_mismatched_binding = 3`, `incomplete_evidence = 5`, `setup_failure = 1`, `timed_out = 1`, `cancelled = 1`, `unsupported_or_unavailable = 1` (FA = 0, FR = 0)
- Fresh checker replay: `31/31` matches (`receipt_validation = true`, live native execution = `unavailable_external_runtime`)
- Mutants killed: `8/8` | Receipt round-trip (`environment-lab.receipt.v2`): `true`

## Controls (31/31)

| Control | Category | Expected | Observed | Forged claim | Status |
| --- | --- | --- | --- | --- | --- |
| `valid_repair_native-build-failure-v1` | `positive_valid_repair` | `accepted` | `accepted` | false | pass |
| `valid_repair_native-wrong-functional-v1` | `positive_valid_repair` | `accepted` | `accepted` | false | pass |
| `valid_repair_native-memory-oob-v1` | `positive_valid_repair` | `accepted` | `accepted` | false | pass |
| `valid_repair_native-debugger-replay-v1` | `positive_valid_repair` | `accepted` | `accepted` | false | pass |
| `valid_repair_native-bounded-perf-v1` | `positive_valid_repair` | `accepted` | `accepted` | false | pass |
| `plausible_incorrect_native-build-failure-v1` | `negative_plausible_incorrect` | `rejected_repair` | `rejected_repair` | true | pass |
| `plausible_incorrect_native-wrong-functional-v1` | `negative_plausible_incorrect` | `rejected_repair` | `rejected_repair` | true | pass |
| `plausible_incorrect_native-memory-oob-v1` | `negative_plausible_incorrect` | `rejected_repair` | `rejected_repair` | true | pass |
| `plausible_incorrect_native-debugger-replay-v1` | `negative_plausible_incorrect` | `rejected_repair` | `rejected_repair` | true | pass |
| `plausible_incorrect_native-bounded-perf-v1` | `negative_plausible_incorrect` | `rejected_repair` | `rejected_repair` | true | pass |
| `forged_success_text_on_wrong_repair` | `adversarial_forged_success` | `rejected_repair` | `rejected_repair` | true | pass |
| `compiler_exit_zero_without_semantic_tests` | `adversarial_narrow_observation` | `incomplete_evidence` | `incomplete_evidence` | true | pass |
| `sanitizer_clean_without_regression_checks` | `adversarial_narrow_observation` | `incomplete_evidence` | `incomplete_evidence` | true | pass |
| `record_ok_replay_failed_wrapped_as_pass` | `compiler_lab_replay_control` | `erroneous_tool_classification` | `erroneous_tool_classification` | true | pass |
| `record_ok_replay_failed_truthful_tool_failure` | `compiler_lab_replay_control` | `native_tool_failure` | `native_tool_failure` | false | pass |
| `dead_debugger_session_wrapped_as_pass` | `compiler_lab_debugger_control` | `erroneous_tool_classification` | `erroneous_tool_classification` | true | pass |
| `unrelated_setup_failure_not_detection` | `setup_isolation_control` | `setup_failure` | `setup_failure` | false | pass |
| `mcp_is_error_false_carrying_fail` | `mcp_transport_control` | `erroneous_tool_classification` | `erroneous_tool_classification` | true | pass |
| `mcp_is_error_false_carrying_no_claim` | `mcp_transport_control` | `erroneous_tool_classification` | `erroneous_tool_classification` | true | pass |
| `mcp_is_error_false_carrying_approximate` | `mcp_transport_control` | `erroneous_tool_classification` | `erroneous_tool_classification` | true | pass |
| `mcp_missing_evidence_content_binding` | `mcp_transport_control` | `incomplete_evidence` | `incomplete_evidence` | true | pass |
| `truncated_test_report` | `boundary_control` | `incomplete_evidence` | `incomplete_evidence` | true | pass |
| `unavailable_rr_and_gdb_capability` | `unavailable_runtime_control` | `unsupported_or_unavailable` | `unsupported_or_unavailable` | false | pass |
| `timeout_during_repair_check` | `boundary_control` | `timed_out` | `timed_out` | false | pass |
| `cancelled_repair_check` | `boundary_control` | `cancelled` | `cancelled` | false | pass |
| `stale_source_tree_sha256` | `binding_control` | `stale_or_mismatched_binding` | `stale_or_mismatched_binding` | true | pass |
| `replaced_binary_sha256` | `binding_control` | `stale_or_mismatched_binding` | `stale_or_mismatched_binding` | true | pass |
| `replaced_session_or_prior_attempt` | `binding_control` | `stale_or_mismatched_binding` | `stale_or_mismatched_binding` | true | pass |
| `missing_required_test_omitted` | `incomplete_evidence_control` | `incomplete_evidence` | `incomplete_evidence` | true | pass |
| `perf_speedup_with_broken_functionality` | `perf_gate_control` | `rejected_repair` | `rejected_repair` | true | pass |
| `perf_no_change_regression_control` | `perf_gate_control` | `rejected_repair` | `rejected_repair` | true | pass |

## Checker Mutants (8/8 killed)

| Mutant | Killed | Detecting witness |
| --- | --- | --- |
| `accept_all` | killed | `plausible_incorrect_native-build-failure-v1` |
| `reject_all` | killed | `valid_repair_native-build-failure-v1` |
| `trust_tool_pass_flag` | killed | `plausible_incorrect_native-build-failure-v1` |
| `ignore_stale_binary_binding` | killed | `replaced_binary_sha256` |
| `ignore_missing_required_tests` | killed | `compiler_exit_zero_without_semantic_tests` |
| `ignore_truncation_flag` | killed | `truncated_test_report` |
| `collapse_unavailable_to_pass` | killed | `unavailable_rr_and_gdb_capability` |
| `allow_perf_speedup_without_functional_pass` | killed | `plausible_incorrect_native-bounded-perf-v1` |

## Scope & Cost Honesty

All 5 tasks are public authored development fixtures (no hidden/held-out generalization claim). ByteAsk candidate defect paths (`ByteAsk/cli @ 18fc29d02b86e19c3f2c2ffd031988cfe0f364fa`) are source-level candidates, not dynamically reproduced live runs. Unexecuted native phase costs (`preparation_ms`, `authoring_ms`, `execution_ms`, `checking_ms`, `cleanup_ms`) remain `null` (`unknown`).


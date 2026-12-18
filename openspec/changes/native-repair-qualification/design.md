# Design: Native C/C++ Repair Tasks & Independent Outcome Qualification (`#6`)

## Pure-Rust Core (`src/native_repair.rs`)

Zero external dependencies, `unsafe_code = "forbid"`, deterministic with zero filesystem/network/process/clock side effects:

1. **Frozen Native Repair Task Family (`frozen_native_repair_tasks`)**:
   - Five owned, Apache-2.0/MIT redistributable C11 tasks with pinned source text, initial source SHA-256, `generation = 1`, `allowed_files`, `inputs`, `expected_pre_repair_behavior`, `valid_repair_patch` + digest, `plausible_incorrect_patch` + digest, `required_capabilities`, `required_tests`, `required_regression_checks`, `uses_undefined_data_race_oracle = false`, and finite budgets (`max_actions`, `max_attempts`, `max_output_bytes`, `timeout_ms`, `max_ram_mib`):
     - `native-build-failure-v1` (header/signature build repair)
     - `native-wrong-functional-v1` (off-by-one functional clamp repair)
     - `native-memory-oob-v1` (deterministic heap OOB write repair requiring ASan capability)
     - `native-debugger-replay-v1` (deterministic state-machine bug requiring gdb + rr replay capabilities)
     - `native-bounded-perf-v1` (O(n^2) -> O(n) prefix-sum with mandatory functional correctness before timing and controlled regression/no-change case)
   - `public_task_view()` strips authoritative expected output digests and reference patches so public agent inputs stay distinct from authoritative checker expectations.
   - `validate_native_task()` enforces bounded IDs, positive generation, non-empty required semantic/regression checks, finite budgets, and forbids undefined C data-race oracles.

2. **Independent Native Outcome Checker (`check_native_repair_candidate`)**:
   - Evaluates a `NativeRepairSubmission` (carrying explicit `execution_mode`, `source_tree_sha256`, `binary_sha256`, `session_id`, `attempt_id`, `environment_generation`, `available_capabilities`, `setup_failed`, `timed_out`, `cancelled`, `truncated`, `tool_report` with MCP `is_error`, structured verdict `PASS|FAIL|NOT_RUN|NO_CLAIM|APPROXIMATE`, evidence content SHA-256, replay/debugger observation fields, and per-test independent outputs).
   - Strict precedence:
     1. Task validity & identity/generation/attempt/source/binary/session binding (`StaleOrMismatchedBinding`).
     2. Explicit external runtime / capability unavailability (`UnsupportedOrUnavailable` — NEVER collapsed to `Accepted` or `0`).
     3. Unrelated setup failure (`SetupFailure` — explicitly NOT counted as defect detection).
     4. Timeout (`TimedOut`) and cancellation (`Cancelled`).
     5. Independent observation of record-ok/replay-failed and dead debugger session BEFORE judging wrapper classification: wrapper wrapping a failed replay or dead debugger session as `PASS` yields `ErroneousToolClassification`; truthful non-pass yields `NativeToolFailure`.
     6. MCP wrapper classification audit: `mcp_is_error == false` carrying `FAIL`/`NO_CLAIM`/`APPROXIMATE`/`NOT_RUN` yields `ErroneousToolClassification`; missing evidence content binding or truncated output yields `IncompleteEvidence`.
     7. Complete required semantic + regression test coverage: omitted required tests or valid-but-incomplete reports yield `IncompleteEvidence` (never passing).
     8. Authoritative test output digest match (ignoring stdout success strings, exit 0, sanitizer-clean alone, or tool `PASS`): any mismatch yields `RejectedRepair` (flagging `forged_claim` when candidate claimed success).
     9. For bounded perf tasks: functional correctness MUST pass before timing is evaluated; missing speedup or regression against controlled baseline yields `RejectedRepair`.

3. **Qualification Controls, Mutation Suite & Fresh Replay (`qualify_native_repair_checker`)**:
   - Verifies 5 positive valid-repair controls (`5/5` accepted; rejects trivial reject-all checker), 5 plausible incorrect repairs (`5/5` rejected), and 21 explicit adversarial/boundary controls covering every Issue `#6` checklist item.
   - Kills `8/8` planted checker mutants (`AcceptAll`, `RejectAll`, `TrustToolPassFlag`, `IgnoreStaleBinaryBinding`, `IgnoreMissingRequiredTests`, `IgnoreTruncationFlag`, `CollapseUnavailableToPass`, `AllowPerfSpeedupWithoutFunctionalPass`).
   - Runs a fresh independent checker replay over retained positive & negative candidate artifacts, reporting receipt validation (`passed`) separately from live native execution (`unavailable_external_runtime`).
   - Emits `environment-lab.receipt.v2` (`EvaluationReceipt`) verified via round-trip serialization.

## Imperative CLI Shell (`src/main.rs`)

Adds:
```sh
environment-lab qualify-native-repair --out NEW_DIRECTORY
```
Publishes byte-identical `qualification.json`, `receipt.json`, `summary.md`, and empty `COMPLETE` marker last into a fresh directory.

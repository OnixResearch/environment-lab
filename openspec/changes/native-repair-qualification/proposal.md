# Native C/C++ Repair Tasks & Independent Outcome Qualification (`#6`)

## Why

GitHub issue `#6` asks Environment Lab to define and qualify one bounded, reproducible native C/C++ repair task family with an independently qualified outcome evaluator before running comparative agent experiments (ordinary shell access vs. qualified typed native debugger/replay tools).

Source inspection of ByteAsk at `18fc29d02b86e19c3f2c2ffd031988cfe0f364fa` identified:
- A structured result contract (`PASS`, `FAIL`, `NOT RUN`, `NO CLAIM`, `APPROXIMATE`).
- Candidate false-success paths in MCP transport (`isError=false` for non-passing verdicts and text-reconstructed results losing evidence/content binding), record/replay (`record.rs` losing replay process status), and debugger sessions (`gdb_session.rs` wrapping session-error text as `PASS`). These are explicitly recorded as source-level candidates, not dynamically reproduced live defects.

Environment Lab owns task semantics, observation/action limits, expected outcomes, and independent checker qualification. Animus (`#20`) owns the live tool adapter/sessions; Compiler Lab (`#228`, `#164`) owns native toolchain/backend fixture qualification; Systems Lab (`#9`) owns protected composition; Kiln (`#46`) owns production candidate acceptance.

## Hypothesis and Comparison Structure

- **Hypothesis**: Freezing 5 owned, redistributable native C11 repair tasks (build failure, wrong functional result, deterministic memory error, debugger/replay investigation, and bounded performance with mandatory functional-correctness gating) together with an independent pure-Rust outcome checker will:
  1. Accept valid repairs and reject plausible incorrect repairs (including repairs printing convincing success text) without trusting compiler exit zero, debugger command completion, sanitizer cleanliness, or tool `PASS` flags alone;
  2. Independently catch all ByteAsk/Compiler Lab candidate defect shapes (`record_ok_replay_failed`, dead debugger session wrapped as `PASS`, `mcp_is_error=false` carrying `FAIL`/`NO_CLAIM`/`APPROXIMATE`, missing evidence/content binding, truncated output, stale source/replaced binary/replaced session/prior attempt, omitted required test, valid-but-incomplete report, and unrelated setup failure that must not count as defect detection);
  3. Preserve exact denominators (`planned == sum(all disjoint outcomes)`), lossless `environment-lab.receipt.v2` provenance, and explicit separation of `bounded_contract_harness` versus `unavailable_external_runtime` (`UnsupportedOrUnavailable` never collapsed to `Accepted` or `0`);
  4. Kill `100%` (`8/8`) of planted checker mutants and reproduce identical semantic verdicts on fresh checker replay.
- **Baseline**: Public authored graph route tasks (`route-contracts-v1`) and RSI simulation lockbox (`envlab-nontrivial-lockbox-v1`), neither of which defines native C/C++ repair task semantics, typed debugger/MCP defect controls, or native capability availability states.
- **Common inputs**: Five frozen, owned C11 repair task specifications (`native-build-failure-v1`, `native-wrong-functional-v1`, `native-memory-oob-v1`, `native-debugger-replay-v1`, `native-bounded-perf-v1`) with pinned initial source SHA-256 digests, allowed file globs, deterministic inputs (zero undefined C data-race oracles), finite budgets, valid repairs, and plausible incorrect candidates.
- **Changed factor**: Addition of pure-Rust module `src/native_repair.rs`, CLI subcommand `qualify-native-repair --out NEW_DIRECTORY`, adversarial + mutation qualification suite, and fresh checker replay verification.

## Metric Meanings, Bounds, and Limitations

- **Execution mode boundary**: Pure-Rust qualification executes in `bounded_contract_harness` mode with zero external dependencies and `unsafe_code = "forbid"`. No live `gcc`/`clang`/`gdb`/`rr`/ASan or ByteAsk MCP process is executed inside `environment-lab`; live native execution is explicitly recorded as `unavailable_external_runtime` (`UnsupportedOrUnavailable`, mapped to `OutcomeKind::Unknown`) and never collapsed to `Accepted` or `0`.
- **Outcome taxonomy**: Disjoint 11-state native outcome taxonomy (`accepted`, `rejected_repair`, `native_tool_failure`, `erroneous_tool_classification`, `stale_or_mismatched_binding`, `incomplete_evidence`, `checker_failure`, `setup_failure`, `timed_out`, `cancelled`, `unsupported_or_unavailable`) conserving `planned == sum(all states)` and mapping losslessly into `environment-lab.receipt.v2` `OutcomeCounts`.
- **Public fixture boundary**: All 5 tasks are public authored development fixtures; they establish checker mechanics and contract qualification, not hidden evaluation or generalization. Cost measurements for unexecuted live native tooling remain explicitly `null` (`unknown`).

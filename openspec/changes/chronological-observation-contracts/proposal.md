# Source-Bound Chronological Observation Contracts vs. Transcript-Only Tasks (`#8`)

## Why

GitHub issue `#8` asks whether ordered, source-bound context improves independently accepted repair outcomes over the same human narration alone under a declared observation/token/tool/cost budget, adapting contract ideas inspired by Attend (`oxidecomputer/attend @ 650cbc045995f2cf58f719cdb28ba3f3f4a2267b`, MIT) and Skepsis (`oxidecomputer/skepsis @ c86cd1f751c90090601384dc70bafad36dc1fb28`, MPL-2.0 in `LICENSE2`).

Environment Lab does not run live editor/clipboard/audio hooks or live LLM trials in its pure-Rust core. Instead, this change builds the bounded deterministic experiment harness and event validator grounded in `#6`'s frozen native repair tasks, using independently authored text observations (separating optional ASR transcription as an explicit factor) and keeping deterministic replay strictly distinct from repeated live model trials and voice-interface usability.

## Hypothesis and Comparison Structure

- **Hypothesis**: Freezing repository/base/snapshot/blob identities and enforcing a finite, strictly chronological observation-event schema with exact UTF-16 selection ranges and untrusted-data isolation will:
  1. Reject future-leakage events (`seq > decision_cutoff_seq` or `timestamp_ms > decision_cutoff_ms`), source-substitution / stale-blob retargeting attempts, interleaved-edit snapshot mismatches, invalid/regressing/gapped sequences, and malformed UTF-16 ranges;
  2. Enforce declared observation/token/byte bounds with explicit truncation reporting and exact per-arm delivered-information manifests across three matched arms (`narration_only`, `narration_plus_chronological_context`, and `valid_reordered_context_control`);
  3. Measure the effect of valid reordered context without requiring deterioration or model self-detection, preserve Skepsis-style draft retention after failed delivery, keep browser/clipboard/source text strictly as untrusted data (never executable instructions or permission), and never treat a fluent explanation or agent success flag as independent acceptance;
  4. Defer any production adoption recommendation for Animus/Kiln/Rats (`defer_adoption_pending_live_model_trials`) until live repeated model trials demonstrate measured benefit beyond deterministic contract replay.
- **Baseline**: `narration_only` arm receiving only the recorded human narration under identical task inputs, independent checker, and token/observation bounds.
- **Common inputs**: Six frozen recorded coding-task observation scenarios grounded in `#6`'s native repair tasks (`native-build-failure-v1`, `native-wrong-functional-v1`, `native-memory-oob-v1`, `native-debugger-replay-v1`, `native-bounded-perf-v1`) with exact repo/base/diff-snapshot/blob SHA-256 bindings and independent checker verification.
- **Changed factor**: Addition of pure-Rust module `src/chronological.rs`, CLI subcommand `compare-chronological-observations --out NEW_DIRECTORY`, strict chronological & source-binding validator, 3-arm deterministic comparison, and adversarial validator controls.

## Metric Meanings, Bounds, and Limitations

- **Execution mode boundary**: Pure-Rust execution runs in `bounded_contract_harness` mode (`unsafe_code = "forbid"`, zero external dependencies, zero copied Attend/Skepsis code, zero hooks/clipboard/audio capture). Repeated live LLM trials and live audio/ASR usability are explicitly recorded as `unavailable_external_runtime` and NEVER substituted by deterministic fixture replay.
- **Public development fixture boundary**: All recorded scenarios are public authored development fixtures separate from protected evaluation and exported training experience (`#1`, `#2`, `#5`).
- **Adoption boundary**: Because no live model trials have been run yet, the adoption decision is explicitly `defer_adoption_pending_live_model_trials`.

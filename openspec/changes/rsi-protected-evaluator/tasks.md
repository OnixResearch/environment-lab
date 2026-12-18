# Implementation tasks

- [x] Author OpenSpec proposal, design, requirements, and task checklist before implementation.
- [x] Freeze `envlab-nontrivial-lockbox-v1` (`8 x 24 = 192` exact 50/50 `nontrivial_local_vs_remote` episodes, seeds `382199201..382199208`) pinned to `rsi-lab @ 8948b339cef809ab329aa8d6fe97968ffa9f9678`, verify `0/15,131` overlap with all prior `rsi-lab` pools, and verify exact `rules.py` (`96/192` multi, `192/192` solo) and `always_prefer_request` (`96/192` multi, `192/192` solo) baselines.
- [x] Implement pure-Rust SHA-256 (`src/sha256.rs`) and strict bounded JSON parser/serializer (`src/json.rs`) rejecting oversized payloads, excessive depth, duplicate keys, and non-standard floats.
- [x] Implement versioned task/environment/checker receipts (`src/receipt.rs`, `#1`) with explicit trust boundaries, 8-state outcome taxonomy, exact denominators, and `route-contracts-v1` receipt round trip.
- [x] Implement pure-Rust exact paired statistics (`src/stats.rs`) matching `rsi-lab`'s paired McNemar / one-sided binomial, stratified exact convolution, and cohort sign-flip tests.
- [x] Implement pure-Rust RSI independent checker, qualification suite with adversarial/mutation controls and independent route reference cross-check, single-use lockbox ledger, and aggregate-only grading envelope with leakage firewall (`src/rsi.rs`, `#2`, `#3`, `#5`, `#10`).
- [x] Extend CLI shell (`src/main.rs`) with `qualify-rsi-checker`, `export-rsi-tasks`, and `grade-rsi-submission` while preserving `benchmark` 100%.
- [x] Add comprehensive unit and integration tests covering `#1`, `#2`, `#3`, `#5`, `#10` without weakening existing seed tests.
- [x] Update `README.md`, `docs/architecture.md`, `docs/source-review.md`, `docs/roadmap.md`, and `openspec/README.md` with exact observed revision pins and trust boundaries.
- [x] Run and pass `cargo fmt --all --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`, `nix flake check --no-update-lock-file`, and 2 repeated local qualification runs proving byte-identical outputs.
- [x] Retain compact deterministic qualification evidence under `evidence/rsi-protected-evaluator/` with empty `COMPLETE` marker and zero `/home/` path leaks.

All tasks above are backed by [retained qualification evidence](../../../evidence/rsi-protected-evaluator/README.md).

# Source-Bound Chronological Observation Contracts Evidence (`#8`)

Executed with pinned Rust `1.85.1` (`nix (Nix) 2.36.0` on `x86_64-linux`). [manifest.json](manifest.json) binds exact source and artifact SHA-256 digests.

## Observed validation

| Check | Observed result |
| --- | --- |
| `cargo fmt --all -- --check` | Passed |
| `cargo clippy --locked --all-targets -- -D warnings` | Passed (0 warnings) |
| `cargo test --locked --all-targets` | 40 passed (28 existing + 12 new across `#6`/`#7`/`#8`/`#9`) |
| `cargo test --locked --doc` | Passed |
| `nix flake check --no-update-lock-file --option builders ''` (`x86_64-linux`) | Passed (`package-and-tests` and `rust-quality`) |
| Two repeated `compare-chronological-observations` runs | All 4 emitted artifacts byte-identical (`diff -ru` exit 0) |

## Scope & comparison summary

- Corpus: `chronological-native-repair-corpus-v1` (6 recorded authored text scenarios grounded in `#6` frozen native repair tasks, inspired by `oxidecomputer/attend @ 650cbc04` [MIT] and `oxidecomputer/skepsis @ c86cd1f7` [MPL-2.0 in `LICENSE2`] with zero copied source code and zero live hooks/clipboard/audio capture).
- Execution mode: `bounded_contract_harness`; repeated live LLM trials and live voice-interface usability are explicitly `unavailable_external_runtime`.
- Scoped adoption decision for Animus/Kiln/Rats: **`defer_adoption_pending_live_model_trials`**.
- Three-arm bounded comparison (`narration_only`, `narration_plus_chronological_context`, `valid_reordered_context_control`): `planned = 6` per arm (`18` total trials, exact denominator conservation across `accepted`/`rejected`/`missing`/`timed_out`/`cancelled`/`invalid`), unsuccessful token costs and truncation manifests explicitly retained.
- Validator controls: `14/14` passed (future `seq` and `timestamp_ms` cutoff rejection, stale blob & interleaved snapshot mismatch rejection with zero silent retargeting, duplicate/regressing/gapped sequence rejection, UTF-16 surrogate-pair validation & split rejection, truncation reporting, untrusted browser/clipboard instruction isolation, failed-delivery draft retention, fluent-explanation forged-success rejection, valid reordered context control measurement), `environment-lab.receipt.v2` round-trip verified.

## Retained artifacts

- [comparison.json](comparison.json) — complete machine-readable 3-arm comparison and validator report.
- [receipt.json](receipt.json) — versioned `environment-lab.receipt.v2` receipt with 8-state outcome counts.
- [summary.md](summary.md) — human-readable comparison summary.
- [manifest.json](manifest.json) — exact source and artifact SHA-256 manifest.
- `COMPLETE` — empty marker created last after all artifacts finished.

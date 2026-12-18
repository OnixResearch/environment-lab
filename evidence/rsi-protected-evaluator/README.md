# RSI Protected Evaluator Qualification Evidence

Executed with pinned Rust `1.85.1` (`nix (Nix) 2.36.0` on `x86_64-linux`). [manifest.json](manifest.json) binds exact source, population, sealed-contract, reference-trace, and artifact SHA-256 digests.

## Observed validation

| Check | Observed result |
| --- | --- |
| `cargo fmt --all -- --check` | Passed |
| `cargo clippy --locked --all-targets -- -D warnings` | Passed (0 warnings) |
| `cargo test --locked --all-targets` | 22 passed (10 seed + 3 core unit + 9 RSI protected evaluator integration/CLI tests) |
| `cargo test --locked --doc` | Passed |
| `nix flake check --no-update-lock-file --builders ""` (`x86_64-linux`) | Passed (`package-and-tests` and `rust-quality`) |
| Two repeated `qualify-rsi-checker` runs | All 4 emitted artifacts byte-identical (`diff -ru` exit 0) |
| Two repeated `export-rsi-tasks` runs | All 4 emitted artifacts byte-identical (`diff -ru` exit 0) |

## Population and checker summary

- Protected population: `envlab-nontrivial-lockbox-v1` (`8 x 24 = 192` exact 50/50 `remote_needed`/`local_needed` episodes, cohort seeds `382199201..382199208`, pinned to `OnixResearch/rsi-lab @ 8948b339cef809ab329aa8d6fe97968ffa9f9678`, `rwkv-clm-sim/15`).
- Disjointness audit: `192` unique `normalized_parent` digests, `0` overlaps across `15,131` excluded `rsi-lab` normalized parents (`v54` + `beyond_rules_lockbox_reservation` + `beyond_rules_aa_control_root` + `weight_compiler_beyond_rules_r1`).
- Clean reference agreement: `rules.py = 96/192` multi (`0/96` `remote_needed`, `96/96` `local_needed`), `192/192` solo (`0` false accepts, `0` false rejects); `always_prefer_request = 96/192` multi (`96/96` `remote_needed`, `0/96` `local_needed`), `192/192` solo (`0` false accepts, `0` false rejects).
- Adversarial controls: `26/26` passed (forged success, honest under-claim independence, crossed identity, missing/duplicate episodes, bounded JSON parser rejection of oversized/deep/duplicate-key/`NaN`/`Infinity`/truncated inputs, export zero-leakage firewall, aggregate-only grading firewall, single-use lockbox second-consumption refusal, and renamed-`lockbox_id` same-population refusal).
- Mutation qualification: `9/9` mutants killed (`5` RSI checker mutants + `4` route checker mutants), `16/16` independent route-reference cross-check agreements (`0` disagreements).

## Retained artifacts and trust boundary

- [qualification.json](qualification.json) — complete machine-readable qualification report.
- [receipt.json](receipt.json) — versioned `environment-lab.receipt.v2` receipt with explicit trust boundary and 8-state outcome counts.
- [export-receipt.json](export-receipt.json) — versioned zero-leakage task export receipt.
- [summary.md](summary.md) — human-readable qualification summary.
- `COMPLETE` — empty marker created last after all artifacts finished.

This evidence establishes finite-corpus independent checker qualification, artifact/API non-leakage, single-use lockbox ledger enforcement, and local deterministic repeatability on `x86_64-linux`. It does not claim live GPU policy execution, learning generalization, or host-level secrecy when `protected/` is stored inside this repository (use an out-of-repo `--sealed-dir` on an evaluator-only host for secrecy).

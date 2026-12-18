# Implementation tasks

- [x] Author OpenSpec proposal, design, requirements, and task checklist for `envlab-nontrivial-lockbox-v4`.
- [x] Generate and seal `envlab-nontrivial-lockbox-v4` (`682199201..=682199208`, `8 x 24 = 192`, `rust_parity_defer = true`) with `0` `normalized_parent` overlap vs `weight_compiler_exclusions_v65.json` (`17,278`) and `0` `normalized_parent` / `scenario_id` / `scenario_hash` overlap vs lockboxes v1..v3 (plus `0` overlap vs Wave K Task A TRAIN `382104101`), exact `rules` / `always_prefer_request` baselines, stripped `expected: {}` public tasks, and a sealed ledger.
- [x] Add `tests/rsi_lockbox_v4.rs` (SHA commitments, `expected: {}`, audit, baselines, library + CLI `qualify-rsi-checker`, sealed ledger + tamper rejection, export determinism, anti-forgery, temporary-copy grading with replay refusal `rc = 1`, committed ledger unchanged).
- [x] Update `openspec/README.md`, `README.md`, and `docs/architecture.md`; leave `Cargo.toml`, `Cargo.lock`, `flake.nix`, `flake.lock`, prior `populations/*`, `protected/*`, and `evidence/*` untouched; zero host-local paths.
- [x] Pass `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`, and `nix flake check --no-update-lock-file --option builders ''` on DGX Spark.

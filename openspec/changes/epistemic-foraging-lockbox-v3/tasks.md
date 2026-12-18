# Implementation tasks

- [x] Author OpenSpec proposal, design, requirements, and task checklist for `envlab-epistemic-foraging-lockbox-v3`.
- [x] Extend `src/epistemic_foraging.rs` with `EPISTEMIC_LOCKBOX_V3_ID` (`69821101..=69821108`) and Wave K TRAIN mirror (`epistemic-foraging-train-self-repair-r1`, `54500001..=54500008`), keeping v1 and v2 byte-identical.
- [x] Seal `envlab-epistemic-foraging-lockbox-v3` (`8 x 12 = 96`, `656` excluded fingerprints, `0` overlap, `blind_commit = 24/96`, controls `0/96`, oracle `96/96`, `status = "sealed"`).
- [x] Add `tests/epistemic_foraging_lockbox_v3.rs` covering integrity, `expected: {}`, anti-forgery, oracle refusal of v1/v2 IDs, and temporary-copy grading with `rc = 1` replay refusal leaving the committed ledger sealed.
- [x] Update `openspec/README.md`, `README.md`, and `docs/architecture.md`; zero host-local paths; no `Cargo.lock` / `flake.lock` / prior lockbox changes.
- [x] Pass `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`, and `nix flake check --no-update-lock-file --option builders ''` on DGX Spark.

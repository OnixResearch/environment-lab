# Implementation tasks (`#8`)

- [x] Author OpenSpec proposal, design, requirements, and task checklist under `openspec/changes/chronological-observation-contracts/` before implementation.
- [x] Implement pure-Rust chronological event schema, strict source-binding/UTF-16/future-leakage validator, 3-arm comparison harness, adversarial controls, and `environment-lab.receipt.v2` receipt generation in `src/chronological.rs`.
- [x] Add `compare-chronological-observations --out NEW_DIRECTORY` CLI subcommand in `src/main.rs` preserving all existing subcommands and publishing deterministic artifacts with an empty `COMPLETE` marker written last.
- [x] Add integration tests in `tests/chronological_observations.rs` verifying future-leakage rejection, stale-blob/interleaved-edit rejection, sequence controls, UTF-16 range validation, truncation reporting, draft retention, untrusted-data isolation, 3-arm accounting, receipt round-trip, CLI 2-run byte-identity, and zero `/home/` leaks.
- [x] Validate formatting, Clippy (`-D warnings`), tests, doctests, `nix flake check --no-update-lock-file --option builders ''`, and retain verified evidence under `evidence/chronological-observation-contracts/`.

All tasks above are backed by [retained evidence](../../../evidence/chronological-observation-contracts/README.md).

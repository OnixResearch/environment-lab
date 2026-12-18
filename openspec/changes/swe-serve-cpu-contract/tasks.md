# Implementation tasks (`#7`)

- [x] Author OpenSpec proposal, design, requirements, and task checklist under `openspec/changes/swe-serve-cpu-contract/` before implementation.
- [x] Implement pure-Rust pinned `ss-sgl24932` CPU contract, independent per-test checker, adversarial/boundary controls, fresh replay, mutation suite, and `environment-lab.receipt.v2` generation in `src/swe_serve.rs`.
- [x] Add `qualify-swe-serve --out NEW_DIRECTORY` CLI subcommand in `src/main.rs` preserving all existing subcommands and publishing deterministic artifacts with an empty `COMPLETE` marker written last.
- [x] Add integration tests in `tests/swe_serve.rs` verifying pinned metadata, separate licensing, non-gating upstream claims, unavailable container honesty, adversarial controls, identity invalidation, mutant killing, receipt round-trip, CLI 2-run byte-identity, and zero `/home/` leaks.
- [x] Validate formatting, Clippy (`-D warnings`), tests, doctests, `nix flake check --no-update-lock-file --option builders ''`, and retain verified evidence under `evidence/swe-serve-cpu-contract/`.

All tasks above are backed by [retained evidence](../../../evidence/swe-serve-cpu-contract/README.md).

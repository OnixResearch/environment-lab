# Implementation tasks (`#6`)

- [x] Author OpenSpec proposal, design, requirements, and task checklist under `openspec/changes/native-repair-qualification/` before implementation.
- [x] Implement pure-Rust frozen native repair task family, independent checker, adversarial/boundary controls, mutation suite, fresh replay verification, and `environment-lab.receipt.v2` receipt generation in `src/native_repair.rs`.
- [x] Add `qualify-native-repair --out NEW_DIRECTORY` CLI subcommand in `src/main.rs` preserving all existing subcommands and publishing deterministic artifacts with an empty `COMPLETE` marker written last.
- [x] Add integration tests in `tests/native_repair.rs` covering frozen tasks, positive/negative/adversarial controls, mutant killing, receipt round-trip, denominator conservation, unavailable runtime honesty, CLI 2-run byte-identity, and zero `/home/` path leaks.
- [x] Validate formatting, Clippy (`-D warnings`), tests, doctests, `nix flake check --no-update-lock-file --option builders ''`, and retain verified evidence under `evidence/native-repair-qualification/`.

All tasks above are backed by [retained evidence](../../../evidence/native-repair-qualification/README.md).

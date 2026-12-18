# Implementation tasks (`#9`)

- [x] Author OpenSpec proposal, design, requirements, and task checklist under `openspec/changes/formal-git-contract/` before implementation.
- [x] Implement pure-Rust `formal-git` model pin, embargo release gate, separated formal-certificate vs. runtime-differential checker, 5 synthetic git-operation specs, known-bad controls, adversarial controls, mutation suite, and `environment-lab.receipt.v2` receipt generation in `src/formal_git.rs`.
- [x] Add `qualify-formal-git --out NEW_DIRECTORY` CLI subcommand in `src/main.rs` preserving all existing subcommands and publishing deterministic artifacts with an empty `COMPLETE` marker written last.
- [x] Add integration tests in `tests/formal_git.rs` verifying embargo gate, unavailable Lean honesty, formal-vs-runtime separation, witness-required divergence, known-bad kills, mutant killing, receipt round-trip, CLI 2-run byte-identity, and zero `/home/` leaks.
- [x] Validate formatting, Clippy (`-D warnings`), tests, doctests, `nix flake check --no-update-lock-file --option builders ''`, and retain verified evidence under `evidence/formal-git-contract/`.

All tasks above are backed by [retained evidence](../../../evidence/formal-git-contract/README.md).

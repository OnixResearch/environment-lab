# Bounded SWE-Serve CPU Task & Checker Contract Evidence (`#7`)

Executed with pinned Rust `1.85.1` (`nix (Nix) 2.36.0` on `x86_64-linux`). [manifest.json](manifest.json) binds exact source and artifact SHA-256 digests.

## Observed validation

| Check | Observed result |
| --- | --- |
| `cargo fmt --all -- --check` | Passed |
| `cargo clippy --locked --all-targets -- -D warnings` | Passed (0 warnings) |
| `cargo test --locked --all-targets` | 40 passed (28 existing + 12 new across `#6`/`#7`/`#8`/`#9`) |
| `cargo test --locked --doc` | Passed |
| `nix flake check --no-update-lock-file --option builders ''` (`x86_64-linux`) | Passed (`package-and-tests` and `rust-quality`) |
| Two repeated `qualify-swe-serve` runs | All 4 emitted artifacts byte-identical (`diff -ru` exit 0) |

## Scope & qualification summary

- Pinned task: `ss-sgl24932` (`NVIDIA/swe-serve @ 84d8fd92739a4a76ceddba56e5a70605921c4ad2`), expansion cap `<= 3` CPU tasks (not all 53 tasks, not H100 GPU or Spark/SM121 port).
- Execution mode: `bounded_contract_harness`; live Docker/Compose + Harbor + SGLang container execution is explicitly `unavailable_external_runtime` and NEVER counts as acceptance or rejection of the no-op candidate.
- Licensing & upstream claims: Apache-2.0 harness license recorded separately from SGLang task source, dependency, model, and container image terms; all upstream README claims remain `unverified_upstream_claim` (`gating = false`); `process_limits_prove_sandbox_isolation = false`.
- Controls: `17/17` passed (`reference_solution_valid`, `noop_candidate_semantic_rejection`, `noop_unavailable_container_runtime_not_rejection`, `noop_setup_failure_not_rejection`, plausible incorrect patch, forged-success stdout & reward=1.0 scalar, missing required test, altered checker bytes, stale candidate/base/image/tests identity invalidation, truncated output, closed-book audit completeness, open-book mode preservation, timeout, cancellation).
- Fresh replay (stripping historical reward scalars): `17/17` matches, identity-change invalidation verified, `8/8` mutants killed, `planned = 17 == sum(all 9 disjoint states)`, `environment-lab.receipt.v2` round-trip verified.

## Retained artifacts

- [qualification.json](qualification.json) — complete machine-readable qualification report.
- [receipt.json](receipt.json) — versioned `environment-lab.receipt.v2` receipt with 8-state outcome counts.
- [summary.md](summary.md) — human-readable qualification summary.
- [manifest.json](manifest.json) — exact source and artifact SHA-256 manifest.
- `COMPLETE` — empty marker created last after all artifacts finished.

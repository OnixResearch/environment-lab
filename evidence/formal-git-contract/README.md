# Formal-Git Lean Model & Differential Checker Contract Evidence (`#9`)

Executed with pinned Rust `1.85.1` (`nix (Nix) 2.36.0` on `x86_64-linux`). [manifest.json](manifest.json) binds exact source and artifact SHA-256 digests.

## Observed validation

| Check | Observed result |
| --- | --- |
| `cargo fmt --all -- --check` | Passed |
| `cargo clippy --locked --all-targets -- -D warnings` | Passed (0 warnings) |
| `cargo test --locked --all-targets` | 40 passed (28 existing + 12 new across `#6`/`#7`/`#8`/`#9`) |
| `cargo test --locked --doc` | Passed |
| `nix flake check --no-update-lock-file --option builders ''` (`x86_64-linux`) | Passed (`package-and-tests` and `rust-quality`) |
| Two repeated `qualify-formal-git` runs | All 4 emitted artifacts byte-identical (`diff -ru` exit 0) |

## Scope & qualification summary

- Upstream provenance & embargo gate: bookmark reference (`https://x.com/NatalieMarleny/status/2113611475554124091`, 2026-11-17); quoted figures (~30% of Git in Lean 4, >100 potential defects, >10k cases) remain non-gating `unverified_author_claims`; `corpus_public = false`, `security_disclosure_complete = false`, `copied_proof_runner = false`, and upstream corpus ingestion is blocked (`blocked_unreleased_embargoed`).
- Execution mode: `bounded_contract_harness`; Lean 4 binary is explicitly `unavailable_external_runtime` (`unavailable_lean_binary`, mapped to `OutcomeKind::Unknown`) and NEVER collapsed to `certified`, `accepted`, or `0`.
- Controls: `24/24` passed across 5 owned synthetic contract-qualification git-operation specs (`git-ref-update-cas-v1`, `git-object-oid-integrity-v1`, `git-index-stage-conflict-v1`, `git-merge-base-ancestry-v1`, `git-refname-validation-v1`): `5` contract-harness bound positive controls, `5` known-bad implementation kills with distinguishing witnesses (ignoring forged success claims), `5` honest Lean-absent controls (`unavailable_lean_binary`), embargoed upstream corpus block, witness-required divergence (`inconclusive_no_witness`), formal-vs-runtime disagreement preservation, stale Lean model pin & mismatched operation digest rejection, unsupported fragment preservation, timeout, and cancellation.
- Denominator conservation: `planned = 24 == sum(all 10 disjoint states)`, `8/8` mutants killed, `environment-lab.receipt.v2` round-trip verified.

## Retained artifacts

- [qualification.json](qualification.json) — complete machine-readable qualification report.
- [receipt.json](receipt.json) — versioned `environment-lab.receipt.v2` receipt with 8-state outcome counts.
- [summary.md](summary.md) — human-readable qualification summary.
- [manifest.json](manifest.json) — exact source and artifact SHA-256 manifest.
- `COMPLETE` — empty marker created last after all artifacts finished.

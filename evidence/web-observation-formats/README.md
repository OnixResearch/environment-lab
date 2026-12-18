# Web-Page Observation Format Comparison Evidence (`#11`)

Executed with pinned Rust `1.85.1` (`nix (Nix) 2.36.0` on `x86_64-linux`). [manifest.json](manifest.json) binds exact source and artifact SHA-256 digests.

## Observed validation

| Check | Observed result |
| --- | --- |
| `cargo fmt --all -- --check` | Passed |
| `cargo clippy --locked --all-targets -- -D warnings` | Passed (0 warnings) |
| `cargo test --locked --all-targets` | 44 passed (40 existing + 4 new for `#11`) |
| `cargo test --locked --doc` | Passed |
| `nix flake check --no-update-lock-file --option builders ''` (`x86_64-linux`) | Passed (`package-and-tests` and `rust-quality`) |
| Two repeated `compare-web-observations` runs | All 4 emitted artifacts byte-identical (`diff -ru` exit 0) |

## Scope & comparison summary

- Corpus: `web-observation-corpus-v1` (6 frozen localhost HTML pages: `page-long-table-v1`, `page-mixed-form-v1`, `page-nested-nav-v1`, `page-modal-dialog-v1`, `page-offscreen-aria-hidden-v1`, `page-embedded-iframe-v1`, each with hand-written required-fact, actionable-element, and forbidden-content manifests).
- Pinned upstream reference: `nhrbuilds/flashbrowse @ c5f1d4d2e1adf33d10ace647e76e3aba85d4e113` (`Apache-2.0`, created `2026-11-07`, `copied_compressor_code = false`, `author_claims_gating = false`; upstream X/README token figures preserved strictly as non-gating unverified claims).
- Fixed named tokenizer: `envlab-wordpunct-v1` (reports UTF-8 bytes and tokens per observation; verified strictly distinct from the naive 4-character estimate on all 18 rows).
- Execution mode: `bounded_contract_harness`; live Chrome + `flashbrowse dump --resource-policy agent-default` localhost capture is explicitly `unavailable_external_runtime`; model execution is `model_free_non_goal`; product adoption is `no_product_adoption_observation_checker_only`.
- Deterministic contract-fixture comparison (`18` rows = `6` pages x `3` formats, all 2-run byte-identical):
  - `raw_html`: `0/6` accepted (`3,787` bytes, `1,713` tokens, `33/34` facts missing iframe inner document, `0/21` emitted-ID addressable actionables, `7/8` forbidden-content false inclusions).
  - `cdp_full_axtree`: `6/6` accepted (`20,271` bytes, `10,088` tokens, `34/34` facts, `21/21` addressable actionables, `0/8` false inclusions).
  - `flashbrowse_axtree`: `6/6` accepted (`1,629` bytes, `624` tokens, `34/34` facts, `21/21` addressable actionables, `0/8` false inclusions).
- Adversarial & boundary controls: `18/18` passed (dropped table cell, truncated >120-char row, `display:none`/`visibility:hidden`/`aria-hidden`/`inert` false inclusions, missing/duplicate/wrong-role emitted action IDs, missing same-origin iframe document, `ignored: true` CDP node credit denial, 2-run nondeterminism flagged `Unverified` before comparison, capture build/launch failures retained as complete rows, timeout/cancellation preserved, unavailable live browser runtime mapped to `Unknown`, tampered manifest digest & malformed CDP JSON mapped to `Invalid`), `9/9` planted checker mutants killed.
- Receipt (`environment-lab.receipt.v2`, round-trip verified): `planned = 36` across all 8 disjoint states (`accepted = 12`, `rejected = 16`, `failed = 2`, `timed_out = 1`, `cancelled = 1`, `invalid = 2`, `unverified = 1`, `unknown = 1`).

## Retained artifacts

- [comparison.json](comparison.json) — complete machine-readable 3-format comparison, corpus manifests, 18 controls, and 9 killed mutants.
- [receipt.json](receipt.json) — versioned `environment-lab.receipt.v2` receipt with exact 8-state outcome counts.
- [summary.md](summary.md) — human-readable comparison summary.
- [manifest.json](manifest.json) — exact source and artifact SHA-256 manifest.
- `COMPLETE` — empty marker created last after all artifacts finished.

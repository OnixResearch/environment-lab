# Epistemic-Foraging Benchmark Qualification Evidence (`#14`)

Executed with pinned Rust `1.85.1` (`nix (Nix) 2.36.0` on `x86_64-linux`). [manifest.json](manifest.json) binds exact source and artifact SHA-256 digests.

## Observed validation

| Check | Observed result |
| --- | --- |
| `cargo fmt --all -- --check` | Passed |
| `cargo clippy --locked --all-targets -- -D warnings` | Passed (0 warnings) |
| `cargo test --locked --all-targets` | 52 passed (48 existing + 4 new for `#14`) |
| `cargo test --locked --doc` | Passed |
| `nix flake check --no-update-lock-file --option builders ''` (`x86_64-linux`) | Passed (`package-and-tests` and `rust-quality`) |
| Two repeated `qualify-epistemic-foraging` runs | All 5 emitted artifacts byte-identical (`diff -ru` exit 0) |

## Scope & qualification summary

- Task family: `epistemic-foraging-v1` (deterministic `SplitMix64`-seeded hidden-state information-gathering episodes with exact 4-way stratified latent targets `LocalityState x RiskState` and exact 50/50 `mneme`-style memory retraction traps `SupersededByActive` vs. `RetractedNoReplacement`).
- Zero-overlap splits: public development split `epistemic-foraging-dev-v1` (`4 x 8 = 32` episodes, cohort seeds `14010001..14010004`) vs. sealed single-use held-out split `epistemic-foraging-heldout-v1` (`4 x 12 = 48` episodes, cohort seeds `24090001..24090004`), `0` fingerprint/hash overlap.
- Stripped public-task export & lockbox: `public_tasks.json` strips `expected` to `{}` on all 48 episodes and excludes all latent fields (`zero_leak_verified = true`). Single-use `LockboxLedger` (`envlab-epistemic-foraging-lockbox-v1`) transitions `sealed -> consumed` on first evaluation and refuses replay.
- Policies & controls independently checked on held-out split (`48` episodes each):
  - `blind_commit_baseline`: `12/48` accepted (`0.2500 <= 0.50`), `0.0000` mean queries/solved, `0/48` Dark-Room stagnation, `0/48` budget violations, `0/48` retraction-trap failures.
  - `dark_room_stagnation_control`: `0/48` accepted, `mean_epistemic_queries_per_solved = null`, `48/48` (`1.0000`) explicitly flagged `dark_room_stagnation: true`.
  - `over_query_budget_exhaustion_control`: `0/48` accepted, `mean_epistemic_queries_per_solved = null`, `48/48` budget violations, `0/48` Dark-Room stagnation.
  - `stale_retracted_trap_control`: `0/48` accepted, `mean_epistemic_queries_per_solved = null`, `48/48` retraction-trap failures.
  - `epistemic_forager_oracle`: `48/48` accepted (`1.0000`), `2.5000` mean epistemic queries/solved (`120/48`), `0/48` budget violations, `0/48` retraction-trap failures, `0/48` Dark-Room stagnation; exact paired dominance over `blind_commit_baseline`: `+36` net gains across 4 cohorts (`p_one_sided = 1.455e-11`, `stratified_exact_p_one_sided = 1.455e-11`).
- Adversarial & boundary qualification: `21/21` controls passed (including passive wait loop + lucky commit still rejected as Dark Room, retracted source citation + lucky commit still rejected, isolated step/query/uncertainty budget violations, tampered scenario hash, post-commit action, hallucinated citation, timeout/cancelled/failed/unverified/unknown states, public-export `expected` leak block, and single-use lockbox replay refusal), `9/9` planted checker mutants killed.
- Receipt (`environment-lab.receipt.v2`, round-trip verified): `planned = 261` across all 8 disjoint states (`accepted = 62`, `rejected = 190`, `failed = 1`, `timed_out = 1`, `cancelled = 1`, `invalid = 4`, `unverified = 1`, `unknown = 1`).
- Honesty & framing: `phenomenal_consciousness_claim = false` (pure engineering agency benchmark); execution mode `bounded_contract_harness`; live external `mneme` memory runtime explicitly `unavailable_external_runtime`.

## Retained artifacts

- [public_tasks.json](public_tasks.json) — stripped public-task export (`expected: {}`) for the 48-episode held-out split.
- [qualification.json](qualification.json) — complete machine-readable qualification report, policy metrics, paired statistics, lockbox verification, 21 controls, and 9 killed mutants.
- [receipt.json](receipt.json) — versioned `environment-lab.receipt.v2` receipt with exact 8-state outcome counts.
- [summary.md](summary.md) — human-readable qualification summary.
- [manifest.json](manifest.json) — exact source and artifact SHA-256 manifest.
- `COMPLETE` — empty 0-byte marker created last after all artifacts finished.

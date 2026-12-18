# Design: Protected Single-Use External Lockbox v2 (`envlab-nontrivial-lockbox-v2`)

## Population Layout

`envlab-nontrivial-lockbox-v2` mirrors `envlab-nontrivial-lockbox-v1` exactly, while leaving `envlab-nontrivial-lockbox-v1`, `evidence/`, `Cargo.toml`, `Cargo.lock`, `flake.nix`, and `flake.lock` 100% untouched:

- `populations/envlab-nontrivial-lockbox-v2/manifest.json` (`environment-lab.protected-population-manifest.v1`):
  - `cohort_seeds = [482199201..=482199208]` (`8 x 24 = 192` episodes, alternating `remote_needed` / `local_needed`).
  - `scenario_id = "envlab-nt2-c{c}-e{e:02}"` (distinct from v1's `envlab-nt-c{c}-e{e:02}`).
  - `disjointness_audit` recording `overlap_count = 0` and `scenario_id_overlap_count = 0` against `envlab-nontrivial-lockbox-v1` (`192` episodes) and `weight_compiler_exclusions_v63.json` (`16,894` normalized parents) using repo-relative / basename provenance only (zero `/home/` paths).
  - Exact SHA-256 commitments to `public_tasks.json`, `sealed_contracts.json`, `reference_traces.json`, and per-episode canonical digests.
- `populations/envlab-nontrivial-lockbox-v2/public_tasks.json` (`environment-lab.rsi-public-tasks.v1`):
  - Complete `192` public scenarios with every task's `"expected"` stripped to `{}`.
- `populations/envlab-nontrivial-lockbox-v2/lockbox_ledger.json` (`environment-lab.lockbox-ledger.v1`):
  - Committed in pre-consumption sealed state (`status = "sealed"`, empty consumption fields, bound to `population_id = "envlab-nontrivial-lockbox-v2"`).
- `protected/envlab-nontrivial-lockbox-v2/sealed_contracts.json` (`environment-lab.rsi-sealed-contracts.v1`):
  - Strictly separated ground-truth expected fact values, root task IDs, multi/solo assignees, resource limits, and per-episode reference pass vectors.
- `protected/envlab-nontrivial-lockbox-v2/reference_traces.json` (`environment-lab.rsi-reference-traces.v1`):
  - Captured clean `rules` (`96/192` multi, `192/192` solo) and `always_prefer_request` (`96/192` multi, `192/192` solo) traces under `rust_parity_defer = true` for independent checker qualification.

## Pure-Rust Core Changes (`src/rsi.rs`)

1. **`LockboxLedger` sealed-state contract**:
   - Accept `status = "sealed"` entries ONLY when all five consumption metadata fields (`attempt_id`, `candidate_sha256`, `root_sha256`, `consumed_at`, `verdict_receipt_sha256`) are empty strings (`""`). Any non-empty consumption field on a `"sealed"` entry is rejected as a tampered consumed receipt.
   - Require `status = "consumed"` entries to carry non-empty `attempt_id` and `consumed_at` plus valid 64-char lowercase hex SHA-256 digests for `candidate_sha256`, `root_sha256`, and `verdict_receipt_sha256`.
   - Reject any other status (e.g., `"open"`).
   - In `grade_lockbox_submission`, verify that a pre-existing `"sealed"` entry for `submission.lockbox_id` is bound to `manifest.population_id`, transition it atomically to `"consumed"` on valid grading, and refuse any subsequent consumption (same or renamed `lockbox_id`).
2. **Population-agnostic `crossed_scenario_id` witness in `qualify_rsi_checker`**:
   - Use `sealed.contracts[0].scenario_id` (distinct from `base_contract = &sealed.contracts[1]`) so `qualify-rsi-checker` works identically across v1, v2, and any future population.

## Verification Strategy

- Integration tests in `tests/rsi_lockbox_v2.rs` validate:
  - `manifest.json`, `public_tasks.json`, `sealed_contracts.json`, `reference_traces.json` cryptographic integrity and `qualify_rsi_checker` passing on v2 with exact `96/192` multi and `192/192` solo reference scores.
  - Zero `normalized_parent` and zero `scenario_id` overlap between committed v1 and v2 populations.
  - Committed `populations/envlab-nontrivial-lockbox-v2/lockbox_ledger.json` remains `status = "sealed"`.
  - CLI `export-rsi-tasks` on v2 exports stripped `expected: {}` tasks deterministically (2-run byte-identical).
  - CLI `grade-rsi-submission` on a temporary copy of v2's sealed `lockbox_ledger.json` grades cleanly, transitions the temp copy to `status = "consumed"`, emits zero-leak aggregate verdicts, refuses 2nd replay (`rc != 0`) and renamed-ID replay (`rc != 0`) without modifying the temp ledger, and rejects tampering `"consumed"` -> `"sealed"` or `"open"`, while leaving the real committed `populations/envlab-nontrivial-lockbox-v2/lockbox_ledger.json` untouched (`status = "sealed"`).

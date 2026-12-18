# Epistemic-Foraging Lockbox v3 Requirements

## Requirement: fresh disjoint lockbox (`envlab-epistemic-foraging-lockbox-v3`)

The lockbox SHALL contain `8 x 12 = 96` `epistemic-foraging-v1` episodes from cohort seeds `69821101..=69821108` with `0` fingerprint, `0` `scenario_hash`, and `0` cohort-seed overlap against dev, held-out, lockbox v1, lockbox v2, and the Wave I/J/K rsi-lab TRAIN splits (`34500001..=34500008`, `44500001..=44500008`, `54500001..=54500008`, `16` per cohort; `656` excluded episodes total). Committed artifacts SHALL contain zero host-local paths and every public task SHALL have `expected: {}`.

### Scenario: exact reference profile

`blind_commit_baseline` SHALL accept `24/96`; `dark_room_stagnation_control`, `stale_retracted_trap_control`, and `over_query_budget_exhaustion_control` SHALL accept `0/96` (with `96` stagnations, retraction-trap failures, and budget violations respectively); `epistemic_forager_oracle` SHALL accept `96/96` with zero stagnation, trap, or budget failures.

## Requirement: v1 and v2 unchanged

Re-sealing v1 and v2 SHALL reproduce the committed v1 and v2 manifests, public tasks, and sealed contracts byte-for-byte.

## Requirement: sealed single-use ledger

`populations/envlab-epistemic-foraging-lockbox-v3/lockbox_ledger.json` SHALL be committed with `status = "sealed"` (1 entry). Grading a temporary copy SHALL consume it once; a second replay SHALL exit `1` without output; submissions naming another lockbox or population SHALL be refused before consumption. The committed ledger SHALL remain byte-identical.

# Epistemic-Foraging Lockbox v2 Requirements

## Requirement: fresh disjoint lockbox (`envlab-epistemic-foraging-lockbox-v2`)

The lockbox SHALL contain `8 x 12 = 96` `epistemic-foraging-v1` episodes from cohort seeds `59821101..=59821108` with `0` fingerprint, `0` `scenario_hash` and `0` cohort-seed overlap against dev, held-out, lockbox v1 and the rsi-lab TRAIN splits (`34500001..=34500008` and `44500001..=44500008`, `16` per cohort). Committed artifacts SHALL contain zero home-directory (`/home`) paths and every public task SHALL have `expected: {}`.

### Scenario: exact reference profile

`blind_commit_baseline` SHALL accept `24/96`; `dark_room_stagnation_control`, `stale_retracted_trap_control` and `over_query_budget_exhaustion_control` SHALL accept `0/96` (with `96` stagnations, retraction-trap failures and budget violations respectively); `epistemic_forager_oracle` SHALL accept `96/96` with zero stagnation, trap or budget failures.

## Requirement: v1 unchanged

`seal-epistemic-foraging-lockbox` without `--lockbox-id` SHALL keep sealing v1 with the original dev + held-out exclusions, reproducing the committed v1 manifest, public tasks and sealed contracts byte-for-byte. Committed v1 files and ledger SHALL be unchanged.

## Requirement: sealed single-use ledger

`populations/envlab-epistemic-foraging-lockbox-v2/lockbox_ledger.json` SHALL be committed with `status = "sealed"`. Grading a temporary copy SHALL consume it once; a second replay SHALL exit `1` without output; submissions naming another lockbox or population SHALL be refused before consumption. The committed ledger SHALL remain byte-identical.

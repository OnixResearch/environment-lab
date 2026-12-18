# Epistemic-Foraging Single-Use Lockbox v2 (`envlab-epistemic-foraging-lockbox-v2`)

## Why

`envlab-epistemic-foraging-lockbox-v1` (`49821101..=49821108`) was consumed once in Wave I (`status = "consumed"`) and refuses every replay. Wave J's continual multi-task candidate needs a second fresh, disjoint, single-use blind epistemic-foraging lockbox that also excludes the rsi-lab TRAIN episodes used in Waves I and J.

## Hypothesis and Comparison Structure

- **Hypothesis**: Sealing `envlab-epistemic-foraging-lockbox-v2` (`8 x 12 = 96`, cohort seeds `59821101..=59821108`) with the unchanged epistemic schemas yields a population with `0` fingerprint / `scenario_hash` / cohort-seed overlap against dev (`32`), held-out (`48`), lockbox v1 (`96`), rsi-lab TRAIN Wave I (`34500001..=34500008 x 16 = 128`) and Wave J (`44500001..=44500008 x 16 = 128`), and the same reference profile as v1: `blind_commit_baseline` `24/96`, `dark_room_stagnation_control` / `stale_retracted_trap_control` / `over_query_budget_exhaustion_control` `0/96`, `epistemic_forager_oracle` `96/96`.
- **Baseline**: lockbox v1 artifacts and v1 sealing behaviour (unchanged; re-sealing v1 reproduces the committed v1 manifest, public tasks and sealed contracts byte-for-byte).
- **Common inputs**: same deterministic generator (`generate_epistemic_split`), budgets, policies and checker.
- **Changed factor**: lockbox id, cohort seeds, and an extended exclusion set (lockbox v1 + mirrored rsi-lab TRAIN splits) for the v2 sealing only.

## Code change

- `src/epistemic_foraging.rs`: `EPISTEMIC_LOCKBOX_V2_ID`, `EPISTEMIC_LOCKBOX_V2_COHORT_SEEDS`, `EPISTEMIC_LOCKBOX_IDS`, rsi-lab TRAIN mirror constants (`EPISTEMIC_RSI_TRAIN_SPLIT_ID = "epistemic-foraging-train-r1"` for Wave I `34500001..=34500008`, `EPISTEMIC_RSI_CONTINUAL_TRAIN_SPLIT_ID = "epistemic-foraging-train-continual-r1"` for Wave J `44500001..=44500008`, `16` per cohort), `epistemic_lockbox_spec`, `epistemic_lockbox_exclusion_splits`, `generate_epistemic_rsi_train_mirror`, and a generic `generate_epistemic_lockbox(lockbox_id)`; `generate_epistemic_lockbox_v1` delegates to it with the original dev + held-out exclusions, and `generate_epistemic_lockbox_v2` adds lockbox v1 and both TRAIN splits. Sealing also refuses cohort-seed and `scenario_hash` overlap with every exclusion split.
- `src/main.rs`: `seal-epistemic-foraging-lockbox [--lockbox-id ID]` (default v1; default directories `populations/<ID>` and `protected/<ID>`; unknown ids exit `2`). Export, grade and oracle already take the population/lockbox identity from `--population-dir` (manifest `population_id`) and the submission/ledger `lockbox_id`, so they serve v2 unchanged.

## Limitations

- The TRAIN mirror reproduces only the public fingerprint derivation of rsi-lab's `generate_epistemic_train_pool`; it was cross-checked once against that generator (`256/256` identical fingerprint and `scenario_hash` lines for both waves). Environment Lab does not read rsi-lab training experiences.
- Fingerprints and scenario hashes embed the split id and cohort seed, so overlap is also excluded by construction; the recorded `excluded_fingerprints_checked = 432` counts the exclusion set, not a similarity measure.

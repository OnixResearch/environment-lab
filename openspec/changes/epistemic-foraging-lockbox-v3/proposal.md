# Epistemic-Foraging Single-Use Lockbox v3 (`envlab-epistemic-foraging-lockbox-v3`)

## Why

`envlab-epistemic-foraging-lockbox-v1` (`49821101..=49821108`) and `envlab-epistemic-foraging-lockbox-v2` (`59821101..=59821108`) have both been consumed (`status = "consumed"`) and refuse every replay. Wave K's damaged-copy self-repair evaluation needs a third fresh, disjoint, single-use blind epistemic-foraging lockbox that excludes dev, held-out, lockboxes v1 and v2, and the rsi-lab TRAIN splits from Waves I, J, and K.

## Hypothesis and Comparison Structure

- **Hypothesis**: Sealing `envlab-epistemic-foraging-lockbox-v3` (`8 x 12 = 96`, cohort seeds `69821101..=69821108`) with the unchanged epistemic schemas yields a population with `0` fingerprint / `scenario_hash` / cohort-seed overlap against dev (`32`), held-out (`48`), lockbox v1 (`96`), lockbox v2 (`96`), rsi-lab TRAIN Wave I (`34500001..=34500008 x 16 = 128`), Wave J (`44500001..=44500008 x 16 = 128`), and Wave K (`54500001..=54500008 x 16 = 128`, total `656` excluded fingerprints), and the exact reference profile: `blind_commit_baseline` `24/96`, `dark_room_stagnation_control` / `stale_retracted_trap_control` / `over_query_budget_exhaustion_control` `0/96`, `epistemic_forager_oracle` `96/96`.
- **Baseline**: lockboxes v1 and v2 and their sealing behaviour (unchanged; re-sealing v1 and v2 reproduces the committed files byte-for-byte).
- **Common inputs**: same deterministic generator (`generate_epistemic_split`), budgets, policies, and independent checker.
- **Changed factor**: lockbox id `envlab-epistemic-foraging-lockbox-v3`, cohort seeds `69821101..=69821108`, and an extended exclusion set (`656` fingerprints) adding lockbox v2 and the Wave K self-repair TRAIN mirror.

## Code change

- `src/epistemic_foraging.rs`: add `EPISTEMIC_LOCKBOX_V3_ID`, `EPISTEMIC_LOCKBOX_V3_COHORT_SEEDS`, `EPISTEMIC_LOCKBOX_V3_EPISODES_PER_COHORT`, `EPISTEMIC_RSI_SELF_REPAIR_TRAIN_SPLIT_ID`, `EPISTEMIC_RSI_TRAIN_WAVE_K_COHORT_SEEDS`, `generate_epistemic_lockbox_v3`, and extend `EPISTEMIC_LOCKBOX_IDS`, `epistemic_lockbox_spec`, and `epistemic_lockbox_exclusion_splits` while keeping v1 and v2 byte-identical.

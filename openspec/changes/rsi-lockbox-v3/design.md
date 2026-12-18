# Design: `envlab-nontrivial-lockbox-v3`

## Artifacts

- `populations/envlab-nontrivial-lockbox-v3/manifest.json` (`environment-lab.protected-population-manifest.v1`): per-episode IDs, seeds, subregimes, `normalized_parent`, `scenario_hash`, canonical public-task / sealed-contract SHA-256s, raw-file SHA-256 commitments for `public_tasks.json`, `sealed_contracts.json` and `reference_traces.json`, declared baselines, and `disjointness_audit`.
- `populations/envlab-nontrivial-lockbox-v3/public_tasks.json` (`environment-lab.rsi-public-tasks.v1`): `192` scenarios with every `tasks[*].expected` stripped to `{}`.
- `populations/envlab-nontrivial-lockbox-v3/lockbox_ledger.json` (`environment-lab.lockbox-ledger.v1`): one entry, `status = "sealed"`, empty consumption fields.
- `protected/envlab-nontrivial-lockbox-v3/sealed_contracts.json` (`environment-lab.rsi-sealed-contracts.v1`) and `reference_traces.json` (`environment-lab.rsi-reference-traces.v1`).

All schemas are identical to v2. `disjointness_audit` keeps every v2 field (`excluded_sources`, `overlap_count`, `population_unique_normalized_parents`, `scenario_id_overlap_count`, `total_excluded_normalized_parents`) and adds `scenario_hash_overlap_count`, `total_excluded_scenario_hashes` and `total_excluded_scenario_ids`; the manifest parser ignores additional audit fields.

## Disjointness audit

Excluded sources, each recorded with its SHA-256:

| Source | Identifiers |
| --- | --- |
| `weight_compiler_exclusions_v64.json` | `17,086` `normalized_parent` |
| `populations/envlab-nontrivial-lockbox-v1/manifest.json` | `192` each of `normalized_parent`, `scenario_id`, `scenario_hash` |
| `populations/envlab-nontrivial-lockbox-v2/manifest.json` | `192` each of `normalized_parent`, `scenario_id`, `scenario_hash` |

The union holds `17,278` unique `normalized_parent` values (v1 is already inside v64). v3 overlap: `0 / 0 / 0` for `normalized_parent` / `scenario_id` / `scenario_hash`.

## Generation

The scratch generator (adapted from the v2 generator) samples `rsi-sim sample --category nontrivial_local_vs_remote --variant {remote_needed|local_needed} --p-intervention 0.0` for episode seed `pool_seed(cohort_seed, "val", e)` (even `e` = `remote_needed`), strips `expected`, runs `rules` and `always_prefer_request` on the stripped tasks with `rust_parity_defer = true`, derives reference outcomes from the sealed contracts, and fails closed unless baselines are exact and overlap is zero. It first regenerated v2 and required byte identity with all five committed v2 artifacts, then generated v3 twice with byte-identical output.

## Verification

`tests/rsi_lockbox_v3.rs` checks SHA commitments, `expected: {}`, the recorded audit (including the SHA-256s of the committed v1/v2 manifests), independent recomputation of `0` overlap against v1/v2, exact subregime baselines, library and CLI `qualify-rsi-checker`, the sealed committed ledger and tamper rejection, export determinism, refusal of leaky public tasks and wrong-population submissions, and temporary-copy grading (first run succeeds, second and renamed replays exit `1`, committed ledger byte-identical and still sealed).

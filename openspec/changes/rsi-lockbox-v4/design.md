# Design: `envlab-nontrivial-lockbox-v4`

## Artifacts

- `populations/envlab-nontrivial-lockbox-v4/manifest.json` (`environment-lab.protected-population-manifest.v1`): per-episode IDs, seeds, subregimes, `normalized_parent`, `scenario_hash`, canonical public-task / sealed-contract SHA-256s, raw-file SHA-256 commitments for `public_tasks.json`, `sealed_contracts.json` and `reference_traces.json`, declared baselines, and `disjointness_audit`.
- `populations/envlab-nontrivial-lockbox-v4/public_tasks.json` (`environment-lab.rsi-public-tasks.v1`): `192` scenarios with every `tasks[*].expected` stripped to `{}`.
- `populations/envlab-nontrivial-lockbox-v4/lockbox_ledger.json` (`environment-lab.lockbox-ledger.v1`): one entry, `status = "sealed"`, empty consumption fields.
- `protected/envlab-nontrivial-lockbox-v4/sealed_contracts.json` (`environment-lab.rsi-sealed-contracts.v1`) and `reference_traces.json` (`environment-lab.rsi-reference-traces.v1`).

## Disjointness audit

Excluded sources, each recorded with its SHA-256:

| Source | Identifiers |
| --- | --- |
| `weight_compiler_exclusions_v65.json` | `17,278` `normalized_parent` |
| `populations/envlab-nontrivial-lockbox-v1/manifest.json` | `192` each of `normalized_parent`, `scenario_id`, `scenario_hash` |
| `populations/envlab-nontrivial-lockbox-v2/manifest.json` | `192` each of `normalized_parent`, `scenario_id`, `scenario_hash` |
| `populations/envlab-nontrivial-lockbox-v3/manifest.json` | `192` each of `normalized_parent`, `scenario_id`, `scenario_hash` |

v4 overlap: `0 / 0 / 0` for `normalized_parent` / `scenario_id` / `scenario_hash` (plus `0` overlap against Wave K Task A TRAIN seed `382104101`).

## Generation

Generated via pure-Rust `rsi-run lockbox seal-nontrivial` (`pool_seed(cohort_seed, "val", e)`, even `e` = `remote_needed`, `rust_parity_defer = true`), stripping `expected` to `{}`, running `rules` and `always_prefer_request` on the stripped tasks, deriving reference outcomes against sealed contracts, and failing closed unless baselines are exact and overlap is zero.

## Verification

`tests/rsi_lockbox_v4.rs` checks SHA commitments, `expected: {}`, zero host-local path leaks, the recorded audit (including SHA-256s of committed v1/v2/v3 manifests), independent recomputation of `0` overlap against v1..v3, exact subregime baselines, library and CLI `qualify-rsi-checker`, the sealed committed ledger and tamper rejection, export determinism, refusal of leaky public tasks and wrong-population submissions, and temporary-copy grading (first run succeeds, second and renamed replays exit `1`, committed ledger byte-identical and still sealed).

# Design: `envlab-epistemic-foraging-lockbox-v3`

## Artifacts (same schemas as lockboxes v1 & v2)

- `populations/envlab-epistemic-foraging-lockbox-v3/manifest.json` (`environment-lab.epistemic-population-manifest.v1`, `excluded_fingerprints_checked = 656`, `overlap_count = 0`).
- `populations/envlab-epistemic-foraging-lockbox-v3/public_tasks.json` (`environment-lab.epistemic-public-tasks.v1`, every `expected: {}`).
- `populations/envlab-epistemic-foraging-lockbox-v3/lockbox_ledger.json` (`status = "sealed"`, empty consumption fields, 1 entry).
- `protected/envlab-epistemic-foraging-lockbox-v3/sealed_contracts.json` (`environment-lab.epistemic-sealed-contracts.v1`).

Produced by `environment-lab seal-epistemic-foraging-lockbox --lockbox-id envlab-epistemic-foraging-lockbox-v3`.

## Exclusion splits (`656` episodes)

| Split | Seeds | Episodes |
| --- | --- | --- |
| `epistemic-foraging-dev-v1` | `14010001..=14010004` | `32` |
| `epistemic-foraging-heldout-v1` | `24090001..=24090004` | `48` |
| `envlab-epistemic-foraging-lockbox-v1` | `49821101..=49821108` | `96` |
| `envlab-epistemic-foraging-lockbox-v2` | `59821101..=59821108` | `96` |
| rsi-lab TRAIN Wave I (`epistemic-foraging-train-r1`) | `34500001..=34500008` | `128` |
| rsi-lab TRAIN Wave J (`epistemic-foraging-train-continual-r1`) | `44500001..=44500008` | `128` |
| rsi-lab TRAIN Wave K (`epistemic-foraging-train-self-repair-r1`) | `54500001..=54500008` | `128` |

v3 overlap: `0` fingerprints, `0` scenario hashes, `0` cohort seeds against every row.

## Verification

`tests/epistemic_foraging_lockbox_v3.rs` checks integrity, SHA-256 commitments, `expected: {}`, `0` overlap against all `656` excluded episodes and committed v1/v2 manifests, the exact five-policy profile, the sealed committed ledger, CLI re-sealing byte-identity for v1/v2/v3, export, oracle service (v1/v2 episode IDs refused), refusal of leaky public tasks and wrong-population submissions, and temporary-copy grading with `rc = 1` replay refusal leaving the committed ledger sealed.

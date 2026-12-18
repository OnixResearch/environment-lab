# Design: `envlab-epistemic-foraging-lockbox-v2`

## Artifacts (same schemas as lockbox v1)

- `populations/envlab-epistemic-foraging-lockbox-v2/manifest.json` (`environment-lab.epistemic-population-manifest.v1`, `excluded_fingerprints_checked = 432`, `overlap_count = 0`).
- `populations/envlab-epistemic-foraging-lockbox-v2/public_tasks.json` (`environment-lab.epistemic-public-tasks.v1`, every `expected: {}`).
- `populations/envlab-epistemic-foraging-lockbox-v2/lockbox_ledger.json` (`status = "sealed"`, empty consumption fields).
- `protected/envlab-epistemic-foraging-lockbox-v2/sealed_contracts.json` (`environment-lab.epistemic-sealed-contracts.v1`).

Produced by `environment-lab seal-epistemic-foraging-lockbox --lockbox-id envlab-epistemic-foraging-lockbox-v2`, which writes with `create_new` and refuses existing directories.

## Exclusion splits

| Split | Seeds | Episodes |
| --- | --- | --- |
| `epistemic-foraging-dev-v1` | `14010001..=14010004` | `32` |
| `epistemic-foraging-heldout-v1` | `24090001..=24090004` | `48` |
| `envlab-epistemic-foraging-lockbox-v1` | `49821101..=49821108` | `96` |
| rsi-lab TRAIN Wave I (`epistemic-foraging-train-r1`) | `34500001..=34500008` | `128` |
| rsi-lab TRAIN Wave J (`epistemic-foraging-train-continual-r1`) | `44500001..=44500008` | `128` |

v2 overlap: `0` fingerprints, `0` scenario hashes, `0` cohort seeds against every row.

## Verification

`tests/epistemic_foraging_lockbox_v2.rs` checks integrity and per-episode sealed-contract SHA-256 commitments, `expected: {}`, `0` overlap against every exclusion split and the committed v1 manifest, the exact five-policy profile, the sealed committed ledger, CLI re-sealing of v1 and v2 byte-identical to the committed files (plus overwrite refusal and unknown-id rejection), export, oracle service (v1 episode ids refused), refusal of leaky public tasks and of submissions bound to the v1 lockbox or population, and temporary-copy grading (first run succeeds with `72` forged blind claims caught, second replay exits `1`, committed ledger byte-identical and still sealed).

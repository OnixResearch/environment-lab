# RSI Single-Use Lockbox Consumption Evidence (`envlab-nontrivial-lockbox-v5`)

Executed with `environment-lab grade-rsi-submission` at `2026-11-26T22:59:55Z`.

## Consumption Summary

- **Lockbox ID:** `envlab-nontrivial-lockbox-v5` (`status = consumed`, persisted atomically in [lockbox_ledger.json](../../populations/envlab-nontrivial-lockbox-v5/lockbox_ledger.json))
- **Population:** `envlab-nontrivial-lockbox-v5` (`8 x 24 = 192` exact 50/50 `remote_needed`/`local_needed` stripped tasks, `tasks[*].expected == {}`, cohort seeds `782199201..=782199208`, `public_tasks_sha256 = 47b75df0f84ff09fd283810c6e71ce53d7fd25bfa078de4a749a1ee812bdd524`, `sealed_contracts_sha256 = c740731f9a91f411bc7b5b714087f448459b8869ec0081b4e48788be99b347f6`)
- **Attempt ID:** `continual-multitask-r2-task-a-lockbox-v5` (Wave N continual 3-task stacking: promoted 2-task unified parent `binary_unified_1` `0ac3ab47…` `rank = 20` vs 3-task unified child `binary_unified_2` `f5d0ef27…` `rank = 29 = 20 + 9` on the exact same single shared `multi_root` matrix, `CandidateBundle 6e688dca…`, `task_id_routing = false`, evaluated 100% in pure Rust CUDA via `rsi-run lockbox eval-gpu` on `gb10-node-2`, `0` Python, `0` stray GPU PIDs)
- **Submission SHA-256:** `448a7e5e331fecf7880d1e2837b8cde1906651684ba911ff45bc248ca55f7c0f`
- **Verdict Receipt SHA-256:** `c1f4022c4df062173f05f98d0dae69336c73546bbd022273551bad695a6b88d4`

## Independent Checker Verdict (Aggregate-Only, Zero Per-Episode Leakage)

| Comparison | Candidate (`binary_unified_2`, `rank = 29`) | Baseline | Net | Cohorts (+ / - / tie) | Exact p (1-sided) | Stratified p (1-sided) |
| --- | --- | --- | --- | --- | --- | --- |
| `candidate_vs_root_multi` (`binary_unified_2` vs `binary_unified_1`) | `164/192` (`85.42%`) | `165/192` (`85.94%`) | `-1` (`+2/-3`, `-0.52 pp`) | — | `8.1250e-1` | `8.1250e-1` |
| `candidate_vs_rules_py_multi` | `164/192` (`85.42%`) | `96/192` (`50.00%`) | `+68` (`+81/-13`, `+35.42 pp`) | `8 / 0 / 0` | `1.8019e-13` | `1.8019e-13` |
| `candidate_vs_always_prefer_request_multi` | `164/192` (`85.42%`) | `96/192` (`50.00%`) | `+68` (`+83/-15`, `+35.42 pp`) | `8 / 0 / 0` | `6.9941e-13` | `6.9941e-13` |
| `solo_retention_candidate_vs_root` | `143/192` (`74.48%`) | `143/192` (`74.48%`) | `+0` (`+0/-0`, `192/192` ties) | `0 / 0 / 8` | `1.0` | `1.0` |

- **Zero catastrophic forgetting on Task A across 3-task stacking:** While simultaneously retaining Task B at `92/96` (`95.83%`) on [envlab-epistemic-foraging-lockbox-v4](../epistemic-foraging-lockbox-v4-consumption/README.md) and acquiring `3×` long-horizon Task C at `58/96` (`60.42%`, `p = 1.37e-7`, `0` violations) on [envlab-epistemic-foraging-v2-lockbox-v4](../epistemic-foraging-v2-lockbox-v4-consumption/README.md) in the exact same `f5d0ef27…` weight matrix (`task_id_routing = false`), `binary_unified_2` retained Task A within `-1` (`165 -> 164/192`, `81/96` `remote_needed`, `83/96` `local_needed`), strongly beat `rules.py` (`p = 1.80e-13`) and `always_prefer_request` (`p = 6.99e-13`), and preserved exact `143 -> 143/192` (`0/0`) solo retention.
- **Integrity & anti-forgery:** `0` forged claims (`multi` and `solo`, both arms), `0` invalid/rejected/unknown/unverified outcomes, `192/192` planned per condition (`384/384` total).
- **Single-use replay refusal verified:** Re-invoking `environment-lab grade-rsi-submission` against the consumed `lockbox_ledger.json` exited non-zero (`rc = 1`).

## Retained Artifacts

- [aggregate_verdict.json](aggregate_verdict.json) — aggregate-only paired counts, exact p-values, outcome taxonomy, and provenance digests.
- [receipt.json](receipt.json) — `environment-lab.receipt.v2` provenance and outcome-taxonomy receipt.
- [summary.md](summary.md) — generated human-readable aggregate verdict summary.
- [lockbox_ledger.json](lockbox_ledger.json) — consumed ledger snapshot.
- `COMPLETE` — marker created after atomic ledger commit and artifact publication.

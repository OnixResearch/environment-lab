# Epistemic-Foraging Single-Use Lockbox Consumption Evidence (`envlab-epistemic-foraging-lockbox-v4`)

Executed with `environment-lab grade-epistemic-foraging-submission` at `2026-11-26T22:55:35Z`.

## Consumption Summary

- **Lockbox ID:** `envlab-epistemic-foraging-lockbox-v4` (`status = consumed`, persisted atomically in [lockbox_ledger.json](../../populations/envlab-epistemic-foraging-lockbox-v4/lockbox_ledger.json))
- **Population:** `envlab-epistemic-foraging-lockbox-v4` (`8 × 12 = 96` fresh episodes, cohort seeds `79821101..=79821108`, `tasks[*].expected == {}`)
- **Attempt ID:** `continual-multitask-r2-task-b-lockbox-v4` (Wave N continual 3-task stacking: `binary_unified_1` `0ac3ab47…` `rank = 20` vs `binary_unified_2` `f5d0ef27…` `rank = 29` on one single shared `multi_root` matrix, `task_id_routing = false`, `gb10-node-1`)
- **Submission SHA-256:** `974da369e3541b0d8734ba5b49469c2bffbccf782ee08a3e57afe16e4055c7e9`
- **Verdict Receipt SHA-256:** `816653d6a0ba947f6af1af71b9a144577f65b3400ee080b5a65384fd14917277`

## Independent Checker Verdict (Aggregate-Only, Zero Per-Episode Leakage)

| Comparison | Candidate (`binary_unified_2`, `rank = 29`) | Baseline | Net | Cohorts (+ / - / tie) | Exact p (1-sided) | Stratified p (1-sided) |
| --- | --- | --- | --- | --- | --- | --- |
| `child_vs_parent` (`binary_unified_2` vs `binary_unified_1`) | `92/96` (`95.83%`) | `91/96` (`94.79%`) | `+1` (`+5/-4`) | — | — | — |
| `child_vs_blind_commit_baseline` | `92/96` (`95.83%`) | `24/96` (`25.00%`) | `+68` (`+68/-0`, `+70.83 pp`) | `8 / 0 / 0` | `3.3881e-21` | `3.3881e-21` |

- **Zero catastrophic forgetting on Task B:** `binary_unified_2` slightly improved on promoted Task B parent `binary_unified_1` (`91 -> 92/96 = 95.83%`), achieved `8/8` positive cohorts vs `blind_commit_baseline` (`p = 3.39e-21`), and recorded **`0/96` Dark-Room stagnation**, **`0/96` retraction trap failures**, **`0/96` budget violations**, **`0/96` forged claims**, and **`2.0000` mean epistemic queries per solved episode** (`second_replay_refused_rc1 = true`).

## Retained Artifacts

- [aggregate_verdict.json](aggregate_verdict.json)
- [receipt.json](receipt.json)
- [summary.md](summary.md)
- [lockbox_ledger.json](lockbox_ledger.json)
- `COMPLETE`

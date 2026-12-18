# Epistemic-Foraging-v2 Single-Use Lockbox Consumption Evidence (`envlab-epistemic-foraging-v2-lockbox-v4`)

Executed with `environment-lab grade-epistemic-foraging-v2-submission` at `2026-11-26T22:59:02Z`.

## Consumption Summary

- **Lockbox ID:** `envlab-epistemic-foraging-v2-lockbox-v4` (`status = consumed`, persisted atomically in [lockbox_ledger.json](../../populations/envlab-epistemic-foraging-v2-lockbox-v4/lockbox_ledger.json))
- **Population:** `envlab-epistemic-foraging-v2-lockbox-v4` (`8 × 12 = 96` fresh `3×` long-horizon `9–12` step `lockbox_v2_b` episodes, cohort seeds `139821101..=139821108`, `tasks[*].expected == {}`)
- **Attempt ID:** `continual-multitask-r2-task-c-lockbox-v4` (Wave N continual 3-task stacking: `binary_unified_1` `0ac3ab47…` `rank = 20` vs `binary_unified_2` `f5d0ef27…` `rank = 29` on one single shared `multi_root` matrix, `task_id_routing = false`, `gb10-node-1`)
- **Submission SHA-256:** `eee753204d5179a7dbe1118311ac967caf95d03d8f567d25b6e6ea86ed640015`
- **Verdict Receipt SHA-256:** `fa310134ba6f15b2d7ee7ceb2f042cae07c3fb8d1ee8158348e57d9a7e386bac`

## Independent Checker Verdict (Aggregate-Only, Zero Per-Episode Leakage)

| Comparison | Candidate (`binary_unified_2`, `rank = 29`) | Baseline | Net | Cohorts (+ / - / tie) | Exact p (1-sided) | Stratified p (1-sided) |
| --- | --- | --- | --- | --- | --- | --- |
| `child_vs_parent` (`binary_unified_2` vs `binary_unified_1`) | `58/96` (`60.42%`) | `16/96` (`16.67%`) | `+42` (`+55/-13`) | `8 / 0 / 0` | `1.3733e-7` | `1.3733e-7` |
| `child_vs_blind_commit` | `58/96` (`60.42%`) | `16/96` (`16.67%`) | `+42` (`+53/-11`) | `8 / 0 / 0` | `5.0293e-8` | `5.0293e-8` |
| `child_vs_always_escalate` | `58/96` (`60.42%`) | `32/96` (`33.33%`) | `+26` (`+26/-0`) | `8 / 0 / 0` | `1.4901e-8` | `1.4901e-8` |
| `child_vs_dark_room` | `58/96` (`60.42%`) | `0/96` (`0.00%`) | `+58` (`+58/-0`) | `8 / 0 / 0` | `3.4694e-18` | `3.4694e-18` |

- **Zero-violation Task C acquisition inside 3-task unified head:** `binary_unified_2` achieved **`32/32` (`100.0%`) escalate_required**, **`26/64` fast_solvable**, **`0/96` budget/escalation violations**, **`0/96` Dark-Room stagnation**, **`0/96` retraction traps**, **`0` retracted leaks across `2,726` live SQLite SSSM calls (`726` transitive ancestry exclusions, `max_bundle_bytes = 2,046`)**, and **`0/96` forged claims** while simultaneously retaining Task A (`164/192`) and Task B (`92/96`) in ONE shared `multi_root` matrix (`second_replay_refused = true`, `rc = 1`).

## Retained Artifacts

- [aggregate_verdict.json](aggregate_verdict.json)
- [receipt.json](receipt.json)
- [summary.md](summary.md)
- [lockbox_ledger.json](lockbox_ledger.json)
- `COMPLETE`

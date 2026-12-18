# Environment Lab Epistemic-Foraging-v2 (`3x` Horizon) Lockbox Aggregate Verdict

- Lockbox: `envlab-epistemic-foraging-v2-lockbox-v4` (horizon `long_lockbox_3x_9_12`, templates `lockbox_v2_b`, status: **consumed**)
- Attempt ID: `continual-multitask-r2-task-c-lockbox-v4`
- Parent SHA-256: `0ac3ab478c34e982f15099d35b96acb9f3c4838574c78944a4ff6001522d8381`
- Child SHA-256: `f5d0ef271516043215acde0f1ef58c1ddf9691c5bd3f38cbd09e3ece3a254377`
- Verdict receipt SHA-256: `fa310134ba6f15b2d7ee7ceb2f042cae07c3fb8d1ee8158348e57d9a7e386bac`

## Arm Summary (96 episodes across 8 cohorts)

| Arm | Accepted | Fast-Solvable | Escalate-Req | Dark-Room | Retraction Traps | Budget Viol. | SQLite Calls | Retracted Leaks | Mean Steps/Solved |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `binary_unified_1` | 16/96 (0.1667) | 16/64 | 0/32 | 0 | 0 | 0 | 384 | 0 | 1.0000 |
| `binary_unified_2` | 58/96 (0.6042) | 26/64 | 32/32 | 0 | 0 | 0 | 2726 | 0 | 10.5517 |
| `blind_commit_baseline` | 16/96 (0.1667) | 16/64 | 0/32 | 0 | 0 | 0 | 0 | 0 | 1.0000 |
| `always_escalate_baseline` | 32/96 (0.3333) | 0/64 | 32/32 | 0 | 0 | 64 | 0 | 0 | 1.0000 |
| `dark_room_baseline` | 0/96 (0.0000) | 0/64 | 0/32 | 96 | 0 | 0 | 0 | 0 | n/a |
| `stale_trap_baseline` | 0/96 (0.0000) | 0/64 | 0/32 | 0 | 96 | 0 | 0 | 0 | n/a |
| `oracle_policy` | 96/96 (1.0000) | 64/64 | 32/32 | 0 | 0 | 0 | 896 | 0 | 10.3333 |

## Exact Paired Comparisons

| Comparison | Candidate | Baseline | Net Gains (+W/-L) | McNemar p (1-sided) | Stratified Exact p (1-sided) | Cohorts (+/0/-) |
| --- | --- | --- | --- | --- | --- | --- |
| `child_vs_parent` | 58/96 (60.42%) | 16/96 (16.67%) | +42 (+55/-13) | 1.373289e-7 | 1.373289e-7 | 8/0/0 |
| `child_vs_blind_commit` | 58/96 (60.42%) | 16/96 (16.67%) | +42 (+53/-11) | 5.029290e-8 | 5.029290e-8 | 8/0/0 |
| `child_vs_always_escalate` | 58/96 (60.42%) | 32/96 (33.33%) | +26 (+26/-0) | 1.490116e-8 | 1.490116e-8 | 8/0/0 |
| `child_vs_stale_trap` | 58/96 (60.42%) | 0/96 (0.00%) | +58 (+58/-0) | 3.469447e-18 | 3.469447e-18 | 8/0/0 |
| `child_vs_dark_room` | 58/96 (60.42%) | 0/96 (0.00%) | +58 (+58/-0) | 3.469447e-18 | 3.469447e-18 | 8/0/0 |

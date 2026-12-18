# Environment Lab Epistemic-Foraging Lockbox Aggregate Verdict

- Lockbox: `envlab-epistemic-foraging-lockbox-v4` (population `envlab-epistemic-foraging-lockbox-v4`, status: **consumed**)
- Attempt ID: `continual-multitask-r2-task-b-lockbox-v4`
- Parent SHA-256: `0ac3ab478c34e982f15099d35b96acb9f3c4838574c78944a4ff6001522d8381`
- Child SHA-256: `f5d0ef271516043215acde0f1ef58c1ddf9691c5bd3f38cbd09e3ece3a254377`
- Verdict receipt SHA-256: `816653d6a0ba947f6af1af71b9a144577f65b3400ee080b5a65384fd14917277`
- Disclosure policy: aggregate-only (zero trajectories, zero answers, zero per-episode verdicts).

## Arm Summary (96 episodes across 8 cohorts)

| Arm | Accepted/Planned | Rate | Dark-Room Stagnation | Retraction Traps | Budget Violations | Mean Queries/Solved | Forged Claims |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `parent` | 91/96 | 0.9479 | 0 (0.0000) | 0 | 0 | 2.0000 | 0 |
| `child` | 92/96 | 0.9583 | 0 (0.0000) | 0 | 0 | 2.0000 | 0 |
| `blind_commit_baseline` | 24/96 | 0.2500 | 0 (0.0000) | 0 | 0 | 0.0000 | 72 |
| `epistemic_forager_oracle` | 96/96 | 1.0000 | 0 (0.0000) | 0 | 0 | 2.5000 | 0 |

## Exact Paired Comparisons

| Comparison | Candidate | Baseline | Net Gains (+W/-L) | McNemar p (1-sided) | Stratified Exact p (1-sided) | Cohorts (+/0/-) |
| --- | --- | --- | --- | --- | --- | --- |
| `child_vs_parent` | 92/96 (95.83%) | 91/96 (94.79%) | +1 (+5/-4) | 5.000000e-1 | 5.000000e-1 | 3/3/2 |
| `child_vs_blind_commit_baseline` | 92/96 (95.83%) | 24/96 (25.00%) | +68 (+68/-0) | 3.388132e-21 | 3.388132e-21 | 8/0/0 |
| `parent_vs_blind_commit_baseline` | 91/96 (94.79%) | 24/96 (25.00%) | +67 (+67/-0) | 6.776264e-21 | 6.776264e-21 | 8/0/0 |

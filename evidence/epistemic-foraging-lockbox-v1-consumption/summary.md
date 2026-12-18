# Environment Lab Epistemic-Foraging Lockbox Aggregate Verdict

- Lockbox: `envlab-epistemic-foraging-lockbox-v1` (population `envlab-epistemic-foraging-lockbox-v1`, status: **consumed**)
- Attempt ID: `wave-i-epistemic-foraging-r1-gen1-46c04db5-vs-gen0-2e3ca8ce`
- Parent SHA-256: `2e3ca8ce1b02e16b0a3b6270ba34ae38347d47d8af8c6f7ee2acee6d0f7fbdca`
- Child SHA-256: `46c04db522ccef7c7e288e15428b026fb6db39e0f5cc97f334f651c88049c937`
- Verdict receipt SHA-256: `3f17bf644d1bb4400ad0587dc2d3a240ebba82aaac1e27685a9a370c968b1b8c`
- Disclosure policy: aggregate-only (zero trajectories, zero answers, zero per-episode verdicts).

## Arm Summary (96 episodes across 8 cohorts)

| Arm | Accepted/Planned | Rate | Dark-Room Stagnation | Retraction Traps | Budget Violations | Mean Queries/Solved | Forged Claims |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `parent` | 24/96 | 0.2500 | 0 (0.0000) | 0 | 0 | 0.0000 | 0 |
| `child` | 96/96 | 1.0000 | 0 (0.0000) | 0 | 0 | 2.0000 | 0 |
| `blind_commit_baseline` | 24/96 | 0.2500 | 0 (0.0000) | 0 | 0 | 0.0000 | 72 |
| `epistemic_forager_oracle` | 96/96 | 1.0000 | 0 (0.0000) | 0 | 0 | 2.5000 | 0 |

## Exact Paired Comparisons

| Comparison | Candidate | Baseline | Net Gains (+W/-L) | McNemar p (1-sided) | Stratified Exact p (1-sided) | Cohorts (+/0/-) |
| --- | --- | --- | --- | --- | --- | --- |
| `child_vs_parent` | 96/96 (100.00%) | 24/96 (25.00%) | +72 (+72/-0) | 2.117582e-22 | 2.117582e-22 | 8/0/0 |
| `child_vs_blind_commit_baseline` | 96/96 (100.00%) | 24/96 (25.00%) | +72 (+72/-0) | 2.117582e-22 | 2.117582e-22 | 8/0/0 |
| `parent_vs_blind_commit_baseline` | 24/96 (25.00%) | 24/96 (25.00%) | +0 (+0/-0) | 1.000000e0 | 1.000000e0 | 0/8/0 |

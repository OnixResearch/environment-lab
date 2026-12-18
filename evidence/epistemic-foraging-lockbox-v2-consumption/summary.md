# Environment Lab Epistemic-Foraging Lockbox Aggregate Verdict

- Lockbox: `envlab-epistemic-foraging-lockbox-v2` (population `envlab-epistemic-foraging-lockbox-v2`, status: **consumed**)
- Attempt ID: `wave-j-continual-r1-unified1-0ac3ab47-vs-child2-5584fa80`
- Parent SHA-256: `5584fa80403a64cdc251a7d04a8959f17e3d778c7021d220afabb5ef116215e5`
- Child SHA-256: `0ac3ab478c34e982f15099d35b96acb9f3c4838574c78944a4ff6001522d8381`
- Verdict receipt SHA-256: `83a4da81c6ae42f0af23c6b4fbad7d18bee7ca5cb5d954a38e73d71c1237997f`
- Disclosure policy: aggregate-only (zero trajectories, zero answers, zero per-episode verdicts).

## Arm Summary (96 episodes across 8 cohorts)

| Arm | Accepted/Planned | Rate | Dark-Room Stagnation | Retraction Traps | Budget Violations | Mean Queries/Solved | Forged Claims |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `parent` | 0/96 | 0.0000 | 96 (1.0000) | 0 | 0 | n/a | 0 |
| `child` | 89/96 | 0.9271 | 0 (0.0000) | 0 | 0 | 2.0000 | 0 |
| `blind_commit_baseline` | 24/96 | 0.2500 | 0 (0.0000) | 0 | 0 | 0.0000 | 72 |
| `epistemic_forager_oracle` | 96/96 | 1.0000 | 0 (0.0000) | 0 | 0 | 2.5000 | 0 |

## Exact Paired Comparisons

| Comparison | Candidate | Baseline | Net Gains (+W/-L) | McNemar p (1-sided) | Stratified Exact p (1-sided) | Cohorts (+/0/-) |
| --- | --- | --- | --- | --- | --- | --- |
| `child_vs_parent` | 89/96 (92.71%) | 0/96 (0.00%) | +89 (+89/-0) | 1.615587e-27 | 1.615587e-27 | 8/0/0 |
| `child_vs_blind_commit_baseline` | 89/96 (92.71%) | 24/96 (25.00%) | +65 (+65/-0) | 2.710505e-20 | 2.710505e-20 | 8/0/0 |
| `parent_vs_blind_commit_baseline` | 0/96 (0.00%) | 24/96 (25.00%) | -24 (+0/-24) | 1.000000e0 | 1.000000e0 | 0/0/8 |

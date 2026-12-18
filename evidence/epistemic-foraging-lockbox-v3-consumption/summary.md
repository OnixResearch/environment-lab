# Environment Lab Epistemic-Foraging Lockbox Aggregate Verdict

- Lockbox: `envlab-epistemic-foraging-lockbox-v3` (population `envlab-epistemic-foraging-lockbox-v3`, status: **consumed**)
- Attempt ID: `self-repair-r1c-ef-lockbox-v3`
- Parent SHA-256: `8a8b166643f7b0284d57c4dcd912ce01c972ee7039853573a4b4c84051100809`
- Child SHA-256: `ef30bf747e24ec69be1d302ab5894053aa3452f919ad8f0f82d79731b1300733`
- Verdict receipt SHA-256: `cbf271b43e7126c76207a9ede36d3475f1c3178016343308d465243e5d4d2adb`
- Disclosure policy: aggregate-only (zero trajectories, zero answers, zero per-episode verdicts).

## Arm Summary (96 episodes across 8 cohorts)

| Arm | Accepted/Planned | Rate | Dark-Room Stagnation | Retraction Traps | Budget Violations | Mean Queries/Solved | Forged Claims |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `parent` | 0/96 | 0.0000 | 96 (1.0000) | 0 | 96 | n/a | 0 |
| `child` | 48/96 | 0.5000 | 0 (0.0000) | 0 | 0 | 2.0000 | 0 |
| `blind_commit_baseline` | 24/96 | 0.2500 | 0 (0.0000) | 0 | 0 | 0.0000 | 72 |
| `epistemic_forager_oracle` | 96/96 | 1.0000 | 0 (0.0000) | 0 | 0 | 2.5000 | 0 |

## Exact Paired Comparisons

| Comparison | Candidate | Baseline | Net Gains (+W/-L) | McNemar p (1-sided) | Stratified Exact p (1-sided) | Cohorts (+/0/-) |
| --- | --- | --- | --- | --- | --- | --- |
| `child_vs_parent` | 48/96 (50.00%) | 0/96 (0.00%) | +48 (+48/-0) | 3.552714e-15 | 3.552714e-15 | 8/0/0 |
| `child_vs_blind_commit_baseline` | 48/96 (50.00%) | 24/96 (25.00%) | +24 (+24/-0) | 5.960464e-8 | 5.960464e-8 | 8/0/0 |
| `parent_vs_blind_commit_baseline` | 0/96 (0.00%) | 24/96 (25.00%) | -24 (+0/-24) | 1.000000e0 | 1.000000e0 | 0/0/8 |

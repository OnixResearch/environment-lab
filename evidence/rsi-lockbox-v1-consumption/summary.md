# Environment Lab RSI Single-Use Lockbox Aggregate Verdict

- Lockbox ID: `envlab-nontrivial-lockbox-v1` (`status = consumed`)
- Population: `envlab-nontrivial-lockbox-v1` (`8 x 24 = 192` episodes)
- Root SHA-256: `2e3ca8ce1b02e16b0a3b6270ba34ae38347d47d8af8c6f7ee2acee6d0f7fbdca`
- Candidate SHA-256: `2e3ca8ce1b02e16b0a3b6270ba34ae38347d47d8af8c6f7ee2acee6d0f7fbdca`
- Verdict receipt SHA-256: `7e70517aaa253a317d2fe653ab201a61df11a8423fc1023cc1c96f32297a28e3`

## Aggregate Paired Comparisons (Zero Per-Episode Leakage)

| Comparison | Candidate | Baseline | Both pass | Cand wins | Base wins | Both fail | Net | Exact p (1-sided) | Stratified p (1-sided) | Cohort sign-flip p |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `candidate_vs_root_multi` | 139/192 (0.7240) | 76/192 (0.3958) | 55 | 84 | 21 | 32 | +63 | 2.078523e-10 | 2.078523e-10 | 3.906250e-3 |
| `candidate_vs_rules_py_multi` | 139/192 (0.7240) | 96/192 (0.5000) | 72 | 67 | 24 | 29 | +43 | 3.674275e-6 | 3.674275e-6 | 3.906250e-3 |
| `candidate_vs_always_prefer_request_multi` | 139/192 (0.7240) | 96/192 (0.5000) | 67 | 72 | 29 | 24 | +43 | 1.118479e-5 | 1.118479e-5 | 3.906250e-3 |
| `solo_retention_candidate_vs_root` | 137/192 (0.7135) | 137/192 (0.7135) | 137 | 0 | 0 | 55 | +0 | 1.000000e0 | 1.000000e0 | 1.000000e0 |
| `solo_retention_candidate_vs_rules_py` | 137/192 (0.7135) | 192/192 (1.0000) | 137 | 0 | 55 | 0 | -55 | 1.000000e0 | 1.000000e0 | 1.000000e0 |

## Outcome Taxonomy & Forged-Success Audit

| Arm | Multi accepted/planned | Multi forged claims | Solo accepted/planned | Solo forged claims | remote_needed | local_needed |
| --- | --- | --- | --- | --- | --- | --- |
| `root` | 76/192 | 0 | 137/192 | 0 | 2/96 | 74/96 |
| `candidate` | 139/192 | 0 | 137/192 | 0 | 67/96 | 72/96 |

Disclosure policy: aggregate paired counts, exact denominators, exact paired p-values, outcome-taxonomy counts, and provenance digests only. Zero trajectories, zero answers, zero per-episode ground-truth verdicts, and zero checker internals are emitted.


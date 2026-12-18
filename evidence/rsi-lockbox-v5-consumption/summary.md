# Environment Lab RSI Single-Use Lockbox Aggregate Verdict

- Lockbox ID: `envlab-nontrivial-lockbox-v5` (`status = consumed`)
- Population: `envlab-nontrivial-lockbox-v5` (`8 x 24 = 192` episodes)
- Root SHA-256: `0ac3ab478c34e982f15099d35b96acb9f3c4838574c78944a4ff6001522d8381`
- Candidate SHA-256: `f5d0ef271516043215acde0f1ef58c1ddf9691c5bd3f38cbd09e3ece3a254377`
- Verdict receipt SHA-256: `c1f4022c4df062173f05f98d0dae69336c73546bbd022273551bad695a6b88d4`

## Aggregate Paired Comparisons (Zero Per-Episode Leakage)

| Comparison | Candidate | Baseline | Both pass | Cand wins | Base wins | Both fail | Net | Exact p (1-sided) | Stratified p (1-sided) | Cohort sign-flip p |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `candidate_vs_root_multi` | 164/192 (0.8542) | 165/192 (0.8594) | 162 | 2 | 3 | 25 | -1 | 8.125000e-1 | 8.125000e-1 | 8.750000e-1 |
| `candidate_vs_rules_py_multi` | 164/192 (0.8542) | 96/192 (0.5000) | 83 | 81 | 13 | 15 | +68 | 1.801887e-13 | 1.801887e-13 | 3.906250e-3 |
| `candidate_vs_always_prefer_request_multi` | 164/192 (0.8542) | 96/192 (0.5000) | 81 | 83 | 15 | 13 | +68 | 6.994093e-13 | 6.994093e-13 | 3.906250e-3 |
| `solo_retention_candidate_vs_root` | 143/192 (0.7448) | 143/192 (0.7448) | 143 | 0 | 0 | 49 | +0 | 1.000000e0 | 1.000000e0 | 1.000000e0 |
| `solo_retention_candidate_vs_rules_py` | 143/192 (0.7448) | 192/192 (1.0000) | 143 | 0 | 49 | 0 | -49 | 1.000000e0 | 1.000000e0 | 1.000000e0 |

## Outcome Taxonomy & Forged-Success Audit

| Arm | Multi accepted/planned | Multi forged claims | Solo accepted/planned | Solo forged claims | remote_needed | local_needed |
| --- | --- | --- | --- | --- | --- | --- |
| `root` | 165/192 | 0 | 143/192 | 0 | 83/96 | 82/96 |
| `candidate` | 164/192 | 0 | 143/192 | 0 | 81/96 | 83/96 |

Disclosure policy: aggregate paired counts, exact denominators, exact paired p-values, outcome-taxonomy counts, and provenance digests only. Zero trajectories, zero answers, zero per-episode ground-truth verdicts, and zero checker internals are emitted.


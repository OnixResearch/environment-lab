# Environment Lab RSI Single-Use Lockbox Aggregate Verdict

- Lockbox ID: `envlab-nontrivial-lockbox-v3` (`status = consumed`)
- Population: `envlab-nontrivial-lockbox-v3` (`8 x 24 = 192` episodes)
- Root SHA-256: `5584fa80403a64cdc251a7d04a8959f17e3d778c7021d220afabb5ef116215e5`
- Candidate SHA-256: `0ac3ab478c34e982f15099d35b96acb9f3c4838574c78944a4ff6001522d8381`
- Verdict receipt SHA-256: `d7c200b1adc85ebe3e4b4c4d06005d22af4d401203743a554b69d5324654c9e7`

## Aggregate Paired Comparisons (Zero Per-Episode Leakage)

| Comparison | Candidate | Baseline | Both pass | Cand wins | Base wins | Both fail | Net | Exact p (1-sided) | Stratified p (1-sided) | Cohort sign-flip p |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `candidate_vs_root_multi` | 152/192 (0.7917) | 150/192 (0.7812) | 149 | 3 | 1 | 39 | +2 | 3.125000e-1 | 3.125000e-1 | 5.000000e-1 |
| `candidate_vs_rules_py_multi` | 152/192 (0.7917) | 96/192 (0.5000) | 83 | 69 | 13 | 27 | +56 | 1.127924e-10 | 1.127924e-10 | 3.906250e-3 |
| `candidate_vs_always_prefer_request_multi` | 152/192 (0.7917) | 96/192 (0.5000) | 69 | 83 | 27 | 13 | +56 | 4.154958e-8 | 4.154958e-8 | 3.906250e-3 |
| `solo_retention_candidate_vs_root` | 150/192 (0.7812) | 150/192 (0.7812) | 150 | 0 | 0 | 42 | +0 | 1.000000e0 | 1.000000e0 | 1.000000e0 |
| `solo_retention_candidate_vs_rules_py` | 150/192 (0.7812) | 192/192 (1.0000) | 150 | 0 | 42 | 0 | -42 | 1.000000e0 | 1.000000e0 | 1.000000e0 |

## Outcome Taxonomy & Forged-Success Audit

| Arm | Multi accepted/planned | Multi forged claims | Solo accepted/planned | Solo forged claims | remote_needed | local_needed |
| --- | --- | --- | --- | --- | --- | --- |
| `root` | 150/192 | 0 | 150/192 | 0 | 68/96 | 82/96 |
| `candidate` | 152/192 | 0 | 150/192 | 0 | 69/96 | 83/96 |

Disclosure policy: aggregate paired counts, exact denominators, exact paired p-values, outcome-taxonomy counts, and provenance digests only. Zero trajectories, zero answers, zero per-episode ground-truth verdicts, and zero checker internals are emitted.


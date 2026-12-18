# Environment Lab RSI Single-Use Lockbox Aggregate Verdict

- Lockbox ID: `envlab-nontrivial-lockbox-v2` (`status = consumed`)
- Population: `envlab-nontrivial-lockbox-v2` (`8 x 24 = 192` episodes)
- Root SHA-256: `0836057f13563c1276baf394bc8c13abca3db0e259b567983201985ce5149c95`
- Candidate SHA-256: `5584fa80403a64cdc251a7d04a8959f17e3d778c7021d220afabb5ef116215e5`
- Verdict receipt SHA-256: `cd9d42ea13f8c9650846434d8b806994d7f24f07268c5f3a02055a2d067e79f2`

## Aggregate Paired Comparisons (Zero Per-Episode Leakage)

| Comparison | Candidate | Baseline | Both pass | Cand wins | Base wins | Both fail | Net | Exact p (1-sided) | Stratified p (1-sided) | Cohort sign-flip p |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `candidate_vs_root_multi` | 157/192 (0.8177) | 132/192 (0.6875) | 127 | 30 | 5 | 30 | +25 | 1.118076e-5 | 1.118076e-5 | 7.812500e-3 |
| `candidate_vs_rules_py_multi` | 157/192 (0.8177) | 96/192 (0.5000) | 83 | 74 | 13 | 22 | +61 | 7.969494e-12 | 7.969494e-12 | 3.906250e-3 |
| `candidate_vs_always_prefer_request_multi` | 157/192 (0.8177) | 96/192 (0.5000) | 74 | 83 | 22 | 13 | +61 | 8.089766e-10 | 8.089766e-10 | 3.906250e-3 |
| `solo_retention_candidate_vs_root` | 153/192 (0.7969) | 153/192 (0.7969) | 153 | 0 | 0 | 39 | +0 | 1.000000e0 | 1.000000e0 | 1.000000e0 |
| `solo_retention_candidate_vs_rules_py` | 153/192 (0.7969) | 192/192 (1.0000) | 153 | 0 | 39 | 0 | -39 | 1.000000e0 | 1.000000e0 | 1.000000e0 |

## Outcome Taxonomy & Forged-Success Audit

| Arm | Multi accepted/planned | Multi forged claims | Solo accepted/planned | Solo forged claims | remote_needed | local_needed |
| --- | --- | --- | --- | --- | --- | --- |
| `root` | 132/192 | 0 | 153/192 | 0 | 63/96 | 69/96 |
| `candidate` | 157/192 | 0 | 153/192 | 0 | 74/96 | 83/96 |

Disclosure policy: aggregate paired counts, exact denominators, exact paired p-values, outcome-taxonomy counts, and provenance digests only. Zero trajectories, zero answers, zero per-episode ground-truth verdicts, and zero checker internals are emitted.


# Environment Lab RSI Single-Use Lockbox Aggregate Verdict

- Lockbox ID: `envlab-nontrivial-lockbox-v4` (`status = consumed`)
- Population: `envlab-nontrivial-lockbox-v4` (`8 x 24 = 192` episodes)
- Root SHA-256: `8a8b166643f7b0284d57c4dcd912ce01c972ee7039853573a4b4c84051100809`
- Candidate SHA-256: `ef30bf747e24ec69be1d302ab5894053aa3452f919ad8f0f82d79731b1300733`
- Verdict receipt SHA-256: `f459e5fecfd2ed7d9f1e3900cf2eca12320f9a275897587b711122ff8c384f62`

## Aggregate Paired Comparisons (Zero Per-Episode Leakage)

| Comparison | Candidate | Baseline | Both pass | Cand wins | Base wins | Both fail | Net | Exact p (1-sided) | Stratified p (1-sided) | Cohort sign-flip p |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `candidate_vs_root_multi` | 120/192 (0.6250) | 7/192 (0.0365) | 4 | 116 | 3 | 69 | +113 | 4.227416e-31 | 4.227416e-31 | 3.906250e-3 |
| `candidate_vs_rules_py_multi` | 120/192 (0.6250) | 96/192 (0.5000) | 46 | 74 | 50 | 22 | +24 | 1.922425e-2 | 1.922425e-2 | 3.906250e-3 |
| `candidate_vs_always_prefer_request_multi` | 120/192 (0.6250) | 96/192 (0.5000) | 74 | 46 | 22 | 50 | +24 | 2.451691e-3 | 2.451691e-3 | 3.906250e-3 |
| `solo_retention_candidate_vs_root` | 138/192 (0.7188) | 138/192 (0.7188) | 138 | 0 | 0 | 54 | +0 | 1.000000e0 | 1.000000e0 | 1.000000e0 |
| `solo_retention_candidate_vs_rules_py` | 138/192 (0.7188) | 192/192 (1.0000) | 138 | 0 | 54 | 0 | -54 | 1.000000e0 | 1.000000e0 | 1.000000e0 |

## Outcome Taxonomy & Forged-Success Audit

| Arm | Multi accepted/planned | Multi forged claims | Solo accepted/planned | Solo forged claims | remote_needed | local_needed |
| --- | --- | --- | --- | --- | --- | --- |
| `root` | 7/192 | 0 | 138/192 | 0 | 7/96 | 0/96 |
| `candidate` | 120/192 | 0 | 138/192 | 0 | 74/96 | 46/96 |

Disclosure policy: aggregate paired counts, exact denominators, exact paired p-values, outcome-taxonomy counts, and provenance digests only. Zero trajectories, zero answers, zero per-episode ground-truth verdicts, and zero checker internals are emitted.


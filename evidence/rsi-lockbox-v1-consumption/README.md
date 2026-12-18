# RSI Single-Use Lockbox Consumption Evidence (`envlab-nontrivial-lockbox-v1`)

Executed with pinned Rust `1.85.1` (`environment-lab grade-rsi-submission`) on `x86_64-linux` at `2026-11-23T06:23:53Z`.

## Consumption Summary

- **Lockbox ID:** `envlab-nontrivial-lockbox-v1` (`status = consumed`, persisted atomically in [lockbox_ledger.json](../../populations/envlab-nontrivial-lockbox-v1/lockbox_ledger.json))
- **Population:** `envlab-nontrivial-lockbox-v1` (`8 × 24 = 192` exact 50/50 `remote_needed`/`local_needed` stripped tasks, `tasks[*].expected == {}`, `public_tasks_sha256 = cea7ddffbf9a69dbaed158df9bbdeb8b8b6daa83b058564ca183d42d669f36f2`, `sealed_contracts_sha256 = 874bf8f7f25b376f25b834bc8136175ea89967b6c4a42b8c045d335773e8d96d`)
- **Attempt ID:** `wave-f-champion-binary-child-1-0836057f` (frozen `root` projection `2e3ca8ce…` vs `CHAMPION = binary_child_1` pure-binary `ResidualHead` `0836057f…` over frozen projection `2e3ca8ce…`, evaluated across 3 DGX Sparks in `1,401.19s` total [`352.91s` embed + `1,048.28s` eval = `1.365 s/episode-rollout`], `0` `CacheMiss`)
- **Submission SHA-256:** `3d5edefed0294ada5c8029c81b960c5b1fe8aedca7d6d5e91817594b6c48512d`
- **Verdict Receipt SHA-256:** `7e70517aaa253a317d2fe653ab201a61df11a8423fc1023cc1c96f32297a28e3`

## Independent Checker Verdict (Aggregate-Only, Zero Per-Episode Leakage)

| Comparison | Candidate (`binary_child_1`) | Baseline | Net | Cohorts (+ / -) | Exact p (1-sided) | Stratified p (1-sided) |
| --- | --- | --- | --- | --- | --- | --- |
| `candidate_vs_root_multi` | `139/192` (`72.40%`) | `76/192` (`39.58%`) | `+63` (`+84/-21`, `+32.81 pp`) | `8 / 0` | `2.0785e-10` | `2.0785e-10` |
| `candidate_vs_rules_py_multi` | `139/192` (`72.40%`) | `96/192` (`50.00%`) | `+43` (`+67/-24`, `+22.40 pp`) | `8 / 0` | `3.6743e-6` | `3.6743e-6` |
| `candidate_vs_always_prefer_request_multi` | `139/192` (`72.40%`) | `96/192` (`50.00%`) | `+43` (`+72/-29`, `+22.40 pp`) | `8 / 0` | `1.1185e-5` | `1.1185e-5` |
| `solo_retention_candidate_vs_root` | `137/192` (`71.35%`) | `137/192` (`71.35%`) | `+0` (`+0/-0`, `192/192` ties) | `0 / 0` | `1.0` | `1.0` |

- **Sub-regime breakdown:** `root` `2/96` (`2.08%`) `remote_needed`, `74/96` (`77.08%`) `local_needed`; `binary_child_1` `67/96` (`69.79%`) `remote_needed`, `72/96` (`75.00%`) `local_needed`.
- **Integrity & anti-forgery:** `0` forged successes (`multi` and `solo`, both arms), `0` crossed identities, `0` invalid/rejected/unknown/unverified outcomes, `192/192` planned == accounted per condition (`384/384` total).
- **Single-use replay refusal verified:** Re-invoking `environment-lab grade-rsi-submission` against the consumed `lockbox_ledger.json` and a fresh `--out` exited non-zero (`rc = 1`: `lockbox 'envlab-nontrivial-lockbox-v1' has already been consumed; single-use lockbox refuses re-evaluation`) with zero files written.

## Retained Artifacts

- [aggregate_verdict.json](aggregate_verdict.json) — aggregate-only paired counts, exact p-values, outcome taxonomy, and provenance digests (zero trajectories, zero answers, zero per-episode ground-truth labels).
- [receipt.json](receipt.json) — `environment-lab.receipt.v2` provenance and outcome-taxonomy receipt.
- [summary.md](summary.md) — generated human-readable aggregate verdict summary.
- `COMPLETE` — empty marker created last after atomic ledger commit and artifact publication.

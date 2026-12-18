# RSI Single-Use Lockbox Consumption Evidence (`envlab-nontrivial-lockbox-v3`)

Executed with `environment-lab grade-rsi-submission` at `2026-11-25T03:09:21Z`.

## Consumption Summary

- **Lockbox ID:** `envlab-nontrivial-lockbox-v3` (`status = consumed`, persisted atomically in [lockbox_ledger.json](../../populations/envlab-nontrivial-lockbox-v3/lockbox_ledger.json))
- **Population:** `envlab-nontrivial-lockbox-v3` (`8 × 24 = 192` exact 50/50 `remote_needed`/`local_needed` stripped tasks, `tasks[*].expected == {}`, cohort seeds `582199201..=582199208`, `public_tasks_sha256 = 8984792cd83ce64667595e7d05b8958a25b2806373828a56ca6a643f2045d321`, `sealed_contracts_sha256 = bfd5c9a44640f61ec501e370c475489bb9c04b7aa08268017aaee27ac33492fb`)
- **Attempt ID:** `wave-j-continual-r1-unified1-0ac3ab47-vs-child2-5584fa80` (Wave J continual multi-task stacking: Task A champion parent `binary_child_2` `5584fa80…` `rank = 12` vs unified continual child `binary_unified_1` `0ac3ab47…` `rank = 20 = 12 + 8` on the exact same single shared `multi_root` route, `CandidateBundle 237a42ef`, `task_id_routing = false`, evaluated 100% in pure Rust CUDA via parallel `rsi-run lockbox eval-gpu` across `gb10-node-2` & `gb10-node-1` + `rsi-run lockbox merge-submission`, `0` Python, `0` stray GPU PIDs)
- **Submission SHA-256:** `f144402a2199e8f3c9a0dc340b75ca701eb2135edc1804f409be5e2b52480c05`
- **Verdict Receipt SHA-256:** `d7c200b1adc85ebe3e4b4c4d06005d22af4d401203743a554b69d5324654c9e7`

## Independent Checker Verdict (Aggregate-Only, Zero Per-Episode Leakage)

| Comparison | Candidate (`binary_unified_1`, `rank = 20`) | Baseline | Net | Cohorts (+ / - / tie) | Exact p (1-sided) | Stratified p (1-sided) |
| --- | --- | --- | --- | --- | --- | --- |
| `candidate_vs_root_multi` (`binary_unified_1` vs `binary_child_2`) | `152/192` (`79.17%`) | `150/192` (`78.12%`) | `+2` (`+3/-1`, `+1.04 pp`) | `1 / 0 / 7` | `3.1250e-1` | `3.1250e-1` |
| `candidate_vs_rules_py_multi` | `152/192` (`79.17%`) | `96/192` (`50.00%`) | `+56` (`+69/-13`, `+29.17 pp`) | `8 / 0 / 0` | `1.1279e-10` | `1.1279e-10` |
| `candidate_vs_always_prefer_request_multi` | `152/192` (`79.17%`) | `96/192` (`50.00%`) | `+56` (`+83/-27`, `+29.17 pp`) | `8 / 0 / 0` | `4.1550e-8` | `4.1550e-8` |
| `solo_retention_candidate_vs_root` | `150/192` (`78.12%`) | `150/192` (`78.12%`) | `+0` (`+0/-0`, `192/192` ties) | `0 / 0 / 8` | `1.0` | `1.0` |

- **Zero catastrophic forgetting on Task A:** While simultaneously acquiring `0/96 -> 89/96` (`92.71%`, `p = 1.62e-27`) on blind [envlab-epistemic-foraging-lockbox-v2](../epistemic-foraging-lockbox-v2-consumption/README.md) using the exact same `0ac3ab47…` weight file, `binary_unified_1` retained **100%+** of `binary_child_2` on blind Task A (`150 -> 152/192`, `+2`, `0/8` negative cohorts, `150 -> 150/192` exact `0/0` solo retention) and strongly outperformed both `rules.py` (`p = 1.13e-10`) and `always_prefer_request` (`p = 4.15e-8`).
- **Sub-regime breakdown:** `binary_child_2` `68/96` (`70.83%`) `remote_needed`, `82/96` (`85.42%`) `local_needed`; `binary_unified_1` `69/96` (`71.88%`, `+1`) `remote_needed`, `83/96` (`86.46%`, `+1`) `local_needed`.
- **Integrity & anti-forgery:** `0` forged successes (`multi` and `solo`, both arms), `0` crossed identities, `0` invalid/rejected/unknown/unverified outcomes, `192/192` planned == accounted per condition (`384/384` total).
- **Single-use replay refusal verified:** Re-invoking `environment-lab grade-rsi-submission` against the consumed `lockbox_ledger.json` and a fresh `--out` exited non-zero (`rc = 1`: `lockbox 'envlab-nontrivial-lockbox-v3' has already been consumed; single-use lockbox refuses re-evaluation`) with zero files written.

## Retained Artifacts

- [aggregate_verdict.json](aggregate_verdict.json) — aggregate-only paired counts, exact p-values, outcome taxonomy, and provenance digests (zero trajectories, zero answers, zero per-episode ground-truth labels).
- [receipt.json](receipt.json) — `environment-lab.receipt.v2` provenance and outcome-taxonomy receipt.
- [summary.md](summary.md) — generated human-readable aggregate verdict summary.
- `COMPLETE` — empty marker created last after atomic ledger commit and artifact publication.

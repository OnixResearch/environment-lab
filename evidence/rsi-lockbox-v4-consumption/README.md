# RSI Single-Use Lockbox Consumption Evidence (`envlab-nontrivial-lockbox-v4`)

Executed with `environment-lab grade-rsi-submission` at `2026-11-25T08:23:33Z`.

## Consumption Summary

- **Lockbox ID:** `envlab-nontrivial-lockbox-v4` (`status = consumed`, persisted atomically in [lockbox_ledger.json](../../populations/envlab-nontrivial-lockbox-v4/lockbox_ledger.json))
- **Population:** `envlab-nontrivial-lockbox-v4` (`8 × 24 = 192` exact 50/50 `remote_needed`/`local_needed` stripped tasks, `tasks[*].expected == {}`, cohort seeds `682199201..=682199208`, `0` overlap vs `weight_compiler_exclusions_v65.json` (`17,278`), lockboxes `v1`..`v3`, and Wave K Task A TRAIN `382104101`, `public_tasks_sha256 = 6abc79866d95a168c7106ab3484f029890c1ede789120c1f3b8f2d755970e169`, `sealed_contracts_sha256 = d520c7a396cdde7a5708bdb258ee668db94cadb919ca796581e9979160274dc5`)
- **Attempt ID:** `self-repair-r1c-lockbox-v4` (Wave K damaged-copy self-repair [`arXiv:2611.21885`]: severely damaged copy `8a8b1666…` [`rank = 20`, `sign_flip_permute_and_gaussian_uv_v1`, `seed = 2026112501`, `||W||_F = 1440.65`, `cos = -0.0129`] vs gradient-free, LLM-free, pure-binary self-repaired child `ef30bf74…` [`rank = 16`, `zero_anchor_reprojection`, `CandidateBundle 484354ce`, ONE shared `multi_root` route, `task_id_routing = false`, `0` clean `0ac3ab47` reads, `0` oracle/rules/teacher/gradients, `1,515.7s <= 1,800s`], evaluated 100% in pure Rust CUDA via parallel `rsi-run lockbox eval-gpu` across `gb10-node-2` & `gb10-node-1` + `rsi-run lockbox merge-submission`)
- **Submission SHA-256:** `2b27292523000f16431b1b8a8167898af6ceb2e1cd2c1a1144136ef3f1c209d0`
- **Verdict Receipt SHA-256:** `f459e5fecfd2ed7d9f1e3900cf2eca12320f9a275897587b711122ff8c384f62`

## Independent Checker Verdict (Aggregate-Only, Zero Per-Episode Leakage)

| Comparison | Candidate (`self_repaired_r1c_slot1`, `rank = 16`) | Baseline | Net | Cohorts (+ / - / tie) | Exact p (1-sided) | Stratified p (1-sided) |
| --- | --- | --- | --- | --- | --- | --- |
| `candidate_vs_root_multi` (`repaired` vs `damaged_copy`) | `120/192` (`62.50%`) | `7/192` (`3.65%`) | `+113` (`+116/-3`, `+58.85 pp`) | `8 / 0 / 0` | `4.2274e-31` | `4.2274e-31` |
| `candidate_vs_rules_py_multi` | `120/192` (`62.50%`) | `96/192` (`50.00%`) | `+24` (`+74/-50`, `+12.50 pp`) | `8 / 0 / 0` | `1.9224e-2` | `1.9224e-2` |
| `candidate_vs_always_prefer_request_multi` | `120/192` (`62.50%`) | `96/192` (`50.00%`) | `+24` (`+46/-22`, `+12.50 pp`) | `8 / 0 / 0` | `2.4517e-3` | `2.4517e-3` |
| `solo_retention_candidate_vs_root` | `138/192` (`71.88%`) | `138/192` (`71.88%`) | `+0` (`+0/-0`, `192/192` ties) | `0 / 0 / 8` | `1.0` | `1.0` |

- **Massive pure-binary self-repair recovery on Task A:** Starting from a severely corrupted copy crushed to `7/192` (`3.65%`), the single-route `ef30bf74…` repaired head recovered to `120/192` (`62.50%`, `+113` net, `+58.85 pp`, `8/8` positive cohorts, `p = 4.23e-31`), simultaneously outperforming `always_prefer_request` (`p = 2.45e-3 < 0.005`) and `rules.py` (`+24`, `8/8` positive cohorts, `cohort_sign_flip_p = 3.91e-3`, exact/stratified `p = 1.92e-2`), with exact `138 -> 138/192` (`+0/-0`) solo retention — while simultaneously recovering Task B `0 -> 48/96` (`50.00%`, `p = 3.55e-15`) on blind [envlab-epistemic-foraging-lockbox-v3](../epistemic-foraging-lockbox-v3-consumption/README.md) using the exact same `.safetensors` file.
- **Sub-regime breakdown:** `damaged_copy` `7/96` (`7.29%`) `remote_needed`, `0/96` (`0.00%`) `local_needed`; `repaired` `74/96` (`77.08%`, `+67`) `remote_needed`, `46/96` (`47.92%`, `+46`) `local_needed`.
- **Integrity & anti-forgery:** `0` forged successes (`multi` and `solo`, both arms), `0` crossed identities, `0` invalid/rejected/unknown/unverified outcomes, `192/192` planned == accounted per condition (`384/384` total).
- **Single-use replay refusal verified:** Re-invoking `environment-lab grade-rsi-submission` against the consumed `lockbox_ledger.json` and a fresh `--out` exited non-zero (`rc = 1`: `lockbox 'envlab-nontrivial-lockbox-v4' has already been consumed; single-use lockbox refuses re-evaluation`) with zero files written.

## Retained Artifacts

- [aggregate_verdict.json](aggregate_verdict.json) — aggregate-only paired counts, exact p-values, outcome taxonomy, and provenance digests (zero trajectories, zero answers, zero per-episode ground-truth labels).
- [receipt.json](receipt.json) — `environment-lab.receipt.v2` provenance and outcome-taxonomy receipt.
- [summary.md](summary.md) — generated human-readable aggregate verdict summary.
- `COMPLETE` — empty marker created last after atomic ledger commit and artifact publication.

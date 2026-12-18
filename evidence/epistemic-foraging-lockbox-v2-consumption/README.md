# Epistemic-Foraging Single-Use Lockbox Consumption Evidence (`envlab-epistemic-foraging-lockbox-v2`)

Executed with `environment-lab grade-epistemic-foraging-submission` at `2026-11-25T02:56:01Z`.

## Consumption Summary

- **Lockbox ID:** `envlab-epistemic-foraging-lockbox-v2` (`status = consumed`, persisted atomically in [lockbox_ledger.json](../../populations/envlab-epistemic-foraging-lockbox-v2/lockbox_ledger.json))
- **Population:** `envlab-epistemic-foraging-lockbox-v2` (`8 × 12 = 96` fresh hidden-state `epistemic-foraging-v1` stripped tasks, `expected == {}`, cohort seeds `59821101..=59821108`, `0` overlap vs dev, held-out, lockbox-v1, Wave I TRAIN `34500001..=34500008`, and Wave J continual TRAIN `44500001..=44500008`, `public_tasks_sha256 = 2f54162806103d077c6b0f806d08d5945b7dbba325baf6928207978e19a51ef0` [canonical `c152ecc2…`], `sealed_contracts_sha256 = 846fefda2709370060e582ec48a6f8ff2d9b8c329099b49b268c22e91b058e51` [canonical `7a3b4227…`])
- **Attempt ID:** `wave-j-continual-r1-unified1-0ac3ab47-vs-child2-5584fa80` (Wave J continual multi-task stacking: Task A champion parent `binary_child_2` `5584fa80…` `rank = 12` vs unified continual child `binary_unified_1` `0ac3ab47…` `rank = 20 = 12 + 8` on the exact same single shared `multi_root` route, `task_id_routing = false`, `0` oracle labels, `0` hand-written heuristics, `0` teacher LLM, `0` gradients, evaluated 100% in pure Rust CUDA via `rsi-run epistemic-foraging eval-lockbox --cuda --require-cuda` on `gb10-node-3`)
- **Submission SHA-256:** `5edbf0723368b6ebc306f16f4dcef801653a6eebf42c498d29a87d668d5aa85e`
- **Verdict Receipt SHA-256:** `83a4da81c6ae42f0af23c6b4fbad7d18bee7ca5cb5d954a38e73d71c1237997f`
- **Engineering-only non-claim:** `phenomenal_consciousness_claim = false`.

## Independent Checker Verdict (Aggregate-Only, Zero Per-Episode Leakage)

| Arm | Accepted / Planned | Rate | Dark-Room Stagnation | Retraction Traps | Budget Violations | Mean Queries / Solved | Forged Claims |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `parent` (`binary_child_2` `5584fa80…`, `rank = 12`) | `0/96` | `0.00%` | `96` (`100.00%`) | `0` | `0` | `n/a` | `0` |
| `child` (`binary_unified_1` `0ac3ab47…`, `rank = 20`) | `89/96` | `92.71%` | `0` (`0.00%`) | `0` | `0` | `2.0000` | `0` |
| `blind_commit_baseline` | `24/96` | `25.00%` | `0` (`0.00%`) | `0` | `0` | `0.0000` | `72` |
| `epistemic_forager_oracle` | `96/96` | `100.00%` | `0` (`0.00%`) | `0` | `0` | `2.5000` | `0` |

| Comparison | Candidate (`child`) | Baseline | Net Gains (+W/-L) | Cohorts (+/0/-) | McNemar p (1-sided) | Stratified Exact p (1-sided) |
| --- | --- | --- | --- | --- | --- | --- |
| `child_vs_parent` | `89/96` (`92.71%`) | `0/96` (`0.00%`) | `+89` (`+89/-0`, `+92.71 pp`) | `8 / 0 / 0` | `1.615587e-27` | `1.615587e-27` |
| `child_vs_blind_commit_baseline` | `89/96` (`92.71%`) | `24/96` (`25.00%`) | `+65` (`+65/-0`, `+67.71 pp`) | `8 / 0 / 0` | `2.710505e-20` | `2.710505e-20` |
| `parent_vs_blind_commit_baseline` | `0/96` (`0.00%`) | `24/96` (`25.00%`) | `-24` (`+0/-24`) | `0 / 0 / 8` | `1.0` | `1.0` |

- **Simultaneous dual-lockbox verification:** Using the exact same `0ac3ab47…` single-route `multi_root` weight file, `binary_unified_1` simultaneously achieved `150 -> 152/192` (`79.17%`, `+2`, `0/0` solo retention, vs `rules.py` `p = 1.13e-10`) on blind Task A [envlab-nontrivial-lockbox-v3](../rsi-lockbox-v3-consumption/README.md).
- **Integrity & anti-forgery:** `0` forged claims on submitted arms (`parent` and `child`), `192/192` planned == accounted (`96` parent + `96` child), zero invalid/timed_out/cancelled/failed/unknown/unverified outcomes.
- **Single-use replay refusal verified:** Immediately re-invoking `environment-lab grade-epistemic-foraging-submission` against the consumed `lockbox_ledger.json` and a fresh `--out-dir` exited with `rc = 1` and created zero output files.

## Retained Artifacts

- [aggregate_verdict.json](aggregate_verdict.json) — aggregate-only paired counts, exact McNemar & stratified p-values, arm metrics, and provenance digests (zero trajectories, zero answers, zero per-episode labels).
- [receipt.json](receipt.json) — `environment-lab.receipt.v2` provenance and outcome-taxonomy receipt.
- [summary.md](summary.md) — generated human-readable aggregate verdict summary.
- `COMPLETE` — empty marker created last after atomic ledger commit and artifact publication.

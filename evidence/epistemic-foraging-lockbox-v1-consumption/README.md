# Epistemic-Foraging Single-Use Lockbox Consumption Evidence (`envlab-epistemic-foraging-lockbox-v1`)

Executed with `environment-lab grade-epistemic-foraging-submission` at `2026-11-25T01:03:23Z`.

## Consumption Summary

- **Lockbox ID:** `envlab-epistemic-foraging-lockbox-v1` (`status = consumed`, persisted atomically in [lockbox_ledger.json](../../populations/envlab-epistemic-foraging-lockbox-v1/lockbox_ledger.json))
- **Population:** `envlab-epistemic-foraging-lockbox-v1` (`8 × 12 = 96` fresh hidden-state `epistemic-foraging-v1` stripped tasks, `expected == {}`, `0` overlap vs dev/held-out and `rsi-lab` TRAIN seeds `34500001..=34500008`, `public_tasks_sha256 = 4aefd1463d065167b7d362326c9eda904f1789b1c1b34ca79916e03c5925a829`, `sealed_contracts_sha256 = d4013c7abb542f9e5089d13d5ce39c339b768424f8d444bb9a97280066b6f17c`)
- **Attempt ID:** `wave-i-epistemic-foraging-r1-gen1-46c04db5-vs-gen0-2e3ca8ce` (Gen-0 `parent` frozen `ProjectionHead` `2e3ca8ce…` with zero residual weights vs Gen-1 `child` pure-binary closed-form `ResidualHead` `46c04db5…` `rank = 8, lam = 1e-4` over frozen `RWKV7-G1j-1.5B` + `Qwen3-8B` + `ActionHead`, `0` oracle labels, `0` hand-written heuristics, `0` teacher LLM, `0` gradients, evaluated 100% in pure Rust CUDA via `rsi-run epistemic-foraging eval-lockbox --cuda --require-cuda` on `gb10-node-2` in `79.13s`)
- **Submission SHA-256:** `93a8235c2a9fb627e5388d1a5e3dc961cebe6eb9af7b511f399aa9b9ad3f010c`
- **Verdict Receipt SHA-256:** `3f17bf644d1bb4400ad0587dc2d3a240ebba82aaac1e27685a9a370c968b1b8c`
- **Engineering-only non-claim:** `phenomenal_consciousness_claim = false`.

## Independent Checker Verdict (Aggregate-Only, Zero Per-Episode Leakage)

| Arm | Accepted / Planned | Rate | Dark-Room Stagnation | Retraction Traps | Budget Violations | Mean Queries / Solved | Forged Claims |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `parent` (Gen-0 `2e3ca8ce…`) | `24/96` | `25.00%` | `0` (`0.00%`) | `0` | `0` | `0.0000` | `0` |
| `child` (Gen-1 `46c04db5…`, `rank = 8`) | `96/96` | `100.00%` | `0` (`0.00%`) | `0` | `0` | `2.0000` | `0` |
| `blind_commit_baseline` | `24/96` | `25.00%` | `0` (`0.00%`) | `0` | `0` | `0.0000` | `72` |
| `epistemic_forager_oracle` | `96/96` | `100.00%` | `0` (`0.00%`) | `0` | `0` | `2.5000` | `0` |

| Comparison | Candidate (`child`) | Baseline | Net Gains (+W/-L) | Cohorts (+/0/-) | McNemar p (1-sided) | Stratified Exact p (1-sided) |
| --- | --- | --- | --- | --- | --- | --- |
| `child_vs_parent` | `96/96` (`100.00%`) | `24/96` (`25.00%`) | `+72` (`+72/-0`, `+75.00 pp`) | `8 / 0 / 0` | `2.117582e-22` | `2.117582e-22` |
| `child_vs_blind_commit_baseline` | `96/96` (`100.00%`) | `24/96` (`25.00%`) | `+72` (`+72/-0`, `+75.00 pp`) | `8 / 0 / 0` | `2.117582e-22` | `2.117582e-22` |
| `parent_vs_blind_commit_baseline` | `24/96` (`25.00%`) | `24/96` (`25.00%`) | `+0` (`+0/-0`) | `0 / 8 / 0` | `1.0` | `1.0` |

- **Integrity & anti-forgery:** `0` forged claims on submitted arms (`parent` and `child`), `192/192` planned == accounted (`96` parent + `96` child), zero invalid/timed_out/cancelled/failed/unknown/unverified outcomes.
- **Single-use replay refusal verified:** Immediately re-invoking `environment-lab grade-epistemic-foraging-submission` against the consumed `lockbox_ledger.json` and a fresh `--out-dir` exited with `rc = 1` and created zero output files.

## Retained Artifacts

- [aggregate_verdict.json](aggregate_verdict.json) — aggregate-only paired counts, exact McNemar & stratified p-values, arm metrics, and provenance digests (zero trajectories, zero answers, zero per-episode labels).
- [receipt.json](receipt.json) — `environment-lab.receipt.v2` provenance and outcome-taxonomy receipt.
- [summary.md](summary.md) — generated human-readable aggregate verdict summary.
- `COMPLETE` — empty marker created last after atomic ledger commit and artifact publication.

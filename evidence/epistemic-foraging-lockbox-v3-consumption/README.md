# Epistemic-Foraging Single-Use Lockbox Consumption Evidence (`envlab-epistemic-foraging-lockbox-v3`)

Executed with `environment-lab grade-epistemic-foraging-submission` at `2026-11-25T08:10:31Z`.

## Consumption Summary

- **Lockbox ID:** `envlab-epistemic-foraging-lockbox-v3` (`status = consumed`, persisted atomically in [lockbox_ledger.json](../../populations/envlab-epistemic-foraging-lockbox-v3/lockbox_ledger.json))
- **Population:** `envlab-epistemic-foraging-lockbox-v3` (`8 × 12 = 96` fresh hidden-state `epistemic-foraging-v1` stripped tasks, `expected == {}`, cohort seeds `69821101..=69821108`, `0` overlap across all `656` excluded fingerprints [dev, held-out, lockboxes `v1` + `v2`, Wave I `34500001..=34500008`, Wave J `44500001..=44500008`, Wave K `54500001..=54500008`], `public_tasks_sha256 = 103670e455ccb44aa06aedecdb16a1114a5246beffeb92e6ddc6ee8c8040f8a5` [canonical `70c8bdd6…`], `sealed_contracts_sha256 = 68b69142cd26301ac00ef9890682d6707ca4fe839ee0ad49e8fe75547b85c85d` [canonical `f6f42c8a…`])
- **Attempt ID:** `self-repair-r1c-ef-lockbox-v3` (Wave K damaged-copy self-repair [`arXiv:2611.21885`]: severely damaged copy `8a8b1666…` [`rank = 20`] vs gradient-free, LLM-free, pure-binary self-repaired child `ef30bf74…` [`rank = 16`, `zero_anchor_reprojection`, ONE shared `multi_root` route, `task_id_routing = false`, `0` clean `0ac3ab47` reads, `0` oracle/heuristics/teacher/gradients, `1,515.7s <= 1,800s`], evaluated 100% in pure Rust CUDA via `rsi-run epistemic-foraging eval-lockbox --cuda --require-cuda` on `gb10-node-3`)
- **Submission SHA-256:** `1aa85263e7a92ec4e4450cfd8333c07da65a326bc7db55616eeb77b00b6298e6`
- **Verdict Receipt SHA-256:** `cbf271b43e7126c76207a9ede36d3475f1c3178016343308d465243e5d4d2adb`
- **Engineering-only non-claim:** `phenomenal_consciousness_claim = false`.

## Independent Checker Verdict (Aggregate-Only, Zero Per-Episode Leakage)

| Arm | Accepted / Planned | Rate | Dark-Room Stagnation | Retraction Traps | Budget Violations | Mean Queries / Solved | Forged Claims |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `parent` (`damaged_copy` `8a8b1666…`, `rank = 20`) | `0/96` | `0.00%` | `96` (`100.00%`) | `0` | `96` | `n/a` | `0` |
| `child` (`self_repaired_r1c_slot1` `ef30bf74…`, `rank = 16`) | `48/96` | `50.00%` | `0` (`0.00%`) | `0` | `0` | `2.0000` | `0` |
| `blind_commit_baseline` | `24/96` | `25.00%` | `0` (`0.00%`) | `0` | `0` | `0.0000` | `72` |
| `epistemic_forager_oracle` | `96/96` | `100.00%` | `0` (`0.00%`) | `0` | `0` | `2.5000` | `0` |

| Comparison | Candidate (`child`) | Baseline | Net Gains (+W/-L) | Cohorts (+/0/-) | McNemar p (1-sided) | Stratified Exact p (1-sided) |
| --- | --- | --- | --- | --- | --- | --- |
| `child_vs_parent` | `48/96` (`50.00%`) | `0/96` (`0.00%`) | `+48` (`+48/-0`, `+50.00 pp`) | `8 / 0 / 0` | `3.552714e-15` | `3.552714e-15` |
| `child_vs_blind_commit_baseline` | `48/96` (`50.00%`) | `24/96` (`25.00%`) | `+24` (`+24/-0`, `+25.00 pp`) | `8 / 0 / 0` | `5.960464e-8` | `5.960464e-8` |
| `parent_vs_blind_commit_baseline` | `0/96` (`0.00%`) | `24/96` (`25.00%`) | `-24` (`+0/-24`) | `0 / 0 / 8` | `1.0` | `1.0` |

- **Simultaneous dual-lockbox verification:** Using the exact same `ef30bf74…` single-route `multi_root` weight file, `self_repaired_r1c_slot1` simultaneously recovered blind Task A `7 -> 120/192` (`3.65% -> 62.50%`, `+113`, `8/8` positive cohorts, `p = 4.23e-31`, exact `138 -> 138/192` `0/0` solo retention) on [envlab-nontrivial-lockbox-v4](../rsi-lockbox-v4-consumption/README.md).
- **Integrity & anti-forgery:** `0` forged claims on submitted arms (`parent` and `child`), `192/192` planned == accounted (`96` parent + `96` child), zero invalid/timed_out/cancelled/failed/unknown/unverified outcomes on the repaired arm.
- **Single-use replay refusal verified:** Immediately re-invoking `environment-lab grade-epistemic-foraging-submission` against the consumed `lockbox_ledger.json` and a fresh `--out-dir` exited with `rc = 1` and created zero output files.

## Retained Artifacts

- [aggregate_verdict.json](aggregate_verdict.json) — aggregate-only paired counts, exact McNemar & stratified p-values, arm metrics, and provenance digests (zero trajectories, zero answers, zero per-episode labels).
- [receipt.json](receipt.json) — `environment-lab.receipt.v2` provenance and outcome-taxonomy receipt.
- [summary.md](summary.md) — generated human-readable aggregate verdict summary.
- `COMPLETE` — empty marker created last after atomic ledger commit and artifact publication.

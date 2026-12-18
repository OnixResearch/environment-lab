# RSI Single-Use Lockbox Consumption Evidence (`envlab-nontrivial-lockbox-v2`)

Executed with pinned Rust `1.85.1` (`environment-lab grade-rsi-submission`) on `x86_64-linux` at `2026-11-24T19:23:49Z`.

## Consumption Summary

- **Lockbox ID:** `envlab-nontrivial-lockbox-v2` (`status = consumed`, persisted atomically in [lockbox_ledger.json](../../populations/envlab-nontrivial-lockbox-v2/lockbox_ledger.json))
- **Population:** `envlab-nontrivial-lockbox-v2` (`8 × 24 = 192` exact 50/50 `remote_needed`/`local_needed` stripped tasks, `tasks[*].expected == {}`, `public_tasks_sha256 = 56e86fd61f249a7c2edbb96550adaef012f7c1576b41a0429bc9d25d56e3e56c`, `sealed_contracts_sha256 = 1b620d97c26e0d52bbe6f6dff424db7bd6bcc809514965c71a3aacd29ce2f9af`)
- **Attempt ID:** `wave-h-gen2-binary-child-2-5584fa80-vs-binary-child-1-0836057f` (Gen-1 `parent = binary_child_1` pure-binary `ResidualHead` `0836057f…` `rank = 8` vs Gen-2 `CHAMPION = binary_child_2` zero-anchor additive-rank `ResidualHead` `5584fa80…` `rank = 12`, `CandidateBundle 4eb4909d`, both over frozen projection `2e3ca8ce…`, evaluated 100% in pure Rust CUDA via `rsi-run lockbox eval-gpu` on `gb10-node-2` in `1,672.51s` total across all `768` episode rollouts + Qwen3-8B pre-embedding, `0` Python, `0` `CacheMiss`, `0` stray GPU PIDs)
- **Submission SHA-256:** `0a4c051024ed01312247a6ed95925977f9a4a9f696df8e2d7576815bd8c419d1`
- **Verdict Receipt SHA-256:** `cd9d42ea13f8c9650846434d8b806994d7f24f07268c5f3a02055a2d067e79f2`

## Independent Checker Verdict (Aggregate-Only, Zero Per-Episode Leakage)

| Comparison | Candidate (`binary_child_2`, `rank = 12`) | Baseline | Net | Cohorts (+ / - / tie) | Exact p (1-sided) | Stratified p (1-sided) |
| --- | --- | --- | --- | --- | --- | --- |
| `candidate_vs_root_multi` (`binary_child_2` vs `binary_child_1`) | `157/192` (`81.77%`) | `132/192` (`68.75%`) | `+25` (`+30/-5`, `+13.02 pp`) | `7 / 0 / 1` | `1.1181e-5` | `1.1181e-5` |
| `candidate_vs_rules_py_multi` | `157/192` (`81.77%`) | `96/192` (`50.00%`) | `+61` (`+74/-13`, `+31.77 pp`) | `8 / 0 / 0` | `7.9695e-12` | `7.9695e-12` |
| `candidate_vs_always_prefer_request_multi` | `157/192` (`81.77%`) | `96/192` (`50.00%`) | `+61` (`+83/-22`, `+31.77 pp`) | `8 / 0 / 0` | `8.0898e-10` | `8.0898e-10` |
| `solo_retention_candidate_vs_root` | `153/192` (`79.69%`) | `153/192` (`79.69%`) | `+0` (`+0/-0`, `192/192` ties) | `0 / 0 / 8` | `1.0` | `1.0` |

- **Sub-regime breakdown:** `binary_child_1` `63/96` (`65.62%`) `remote_needed`, `69/96` (`71.88%`) `local_needed`; `binary_child_2` `74/96` (`77.08%`, `+11`) `remote_needed`, `83/96` (`86.46%`, `+14`) `local_needed`.
- **Integrity & anti-forgery:** `0` forged successes (`multi` and `solo`, both arms), `0` crossed identities, `0` invalid/rejected/unknown/unverified outcomes, `192/192` planned == accounted per condition (`384/384` total).
- **Single-use replay refusal verified:** Re-invoking `environment-lab grade-rsi-submission` against the consumed `lockbox_ledger.json` and a fresh `--out` exited non-zero (`rc = 1`: `lockbox 'envlab-nontrivial-lockbox-v2' has already been consumed; single-use lockbox refuses re-evaluation`) with zero files written.

## Retained Artifacts

- [aggregate_verdict.json](aggregate_verdict.json) — aggregate-only paired counts, exact p-values, outcome taxonomy, and provenance digests (zero trajectories, zero answers, zero per-episode ground-truth labels).
- [receipt.json](receipt.json) — `environment-lab.receipt.v2` provenance and outcome-taxonomy receipt.
- [summary.md](summary.md) — generated human-readable aggregate verdict summary.
- `COMPLETE` — empty marker created last after atomic ledger commit and artifact publication.

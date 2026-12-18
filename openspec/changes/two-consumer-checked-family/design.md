# Design: Two-Consumer Checked Task Family (`#4`)

## Architecture: One Pure-Rust Checker Core + Two Explicit Local Profile Adapters

All external dependencies remain zero (pure Rust `std`, `unsafe_code = "forbid"`, Rust `1.85.1`, offline/locked Cargo and Nix builds):

### 1. Frozen Corpus (`populations/two-consumer-nontrivial-v1/`)
Content-addressed via SHA-256 in `manifest.json` (`schema_version = "environment-lab.two-consumer-manifest.v1"`), with zero `/home/` paths:
- `manifest.json` — Pinned `OnixResearch/rsi-lab @ 7034de13e8d8db01a24508e6336f1f3012225d6a` and `0736fdc688bba666522b8135b129aca359d468bb` (`swarm` binary `0958dffb…`), `triton_pin` `31b2b1ce…`, candidate pair (`root` `2e3ca8ce…` / bundle `5c2461cf…` vs. `binary_child_1` `0836057f…` / CandidateBundle `9ecd9f13…`), upstream execution timing provenance, and SHA-256 digests of all 5 data files.
- `task_contracts.json` — Frozen `nontrivial_local_vs_remote` contracts (`224` scenarios: `192` Wave E VAL + `16` Wave E `4b` det + `16` Wave E `4c` prod), recording `scenario_id`, `scenario_hash` (at frozen `timeout_ms = 1000`), optional `runtime_scenario_hash` (at `4c` overridden `timeout_ms = 120000`), `normalized_parent`, `seed`, `subregime`, `s0_latency_ms`, and `root_tasks` (`id`, `multi_assignee`, `solo_assignee`, `expected`).
- `python_sim_receipts.json` — Profile A (`rsi-python-sim`) native-shaped receipts from Wave E `20261122-beyond-rules-r1-val` (`768` receipts: `root` and `binary_child_1`, `multi` and `solo`, `192` scenarios each), with deterministic `World` replay root answers verified `768/768` against `parent.json`/`child.json`.
- `python_sim_shared_suite_receipts.json` — Profile A (`rsi-python-sim`, `rules.py` and `always_prefer_request`) receipts executed on the exact same `32` scenarios (`16` `4b` + `16` `4c`) as Profile B (`128` receipts), demonstrating direct same-`scenario_id` / same-`scenario_hash` cross-consumer checking.
- `live_rust_det_receipts.json` — Profile B (`rsi-live-rust-eval`) native-shaped receipts from `4b` (`sealed_beyond_rules_r1_det_20261122`, `--deterministic-eval`, `timeout_ms = 1000`, `64` receipts) extracted from `eval.jsonl` + `eval.jsonl.identity.json` + `traces/*/local-trace.jsonl`.
- `live_rust_prod_receipts.json` — Profile B (`rsi-live-rust-eval`) native-shaped receipts from `4c` (`sealed_beyond_rules_r1_prod_20261122`, production wall-clock, `timeout_ms = 120000`, `64` receipts) extracted from `eval.jsonl` + `eval.jsonl.identity.json` + `traces/*/local-trace.jsonl`.

### 2. Pure-Rust Core Module (`src/consumers.rs`)
No filesystem, clock, network, randomness, or process calls live in `src/consumers.rs`. It reuses `crate::rsi::check_rsi_episode`, `crate::receipt::EvaluationReceipt`, `crate::stats`, `crate::json`, and `crate::sha256`:

1. **Consumer Outcome Taxonomy (`ConsumerRowStatus` & `ConsumerOutcomeCounts`)**:
   - Disjoint 8-state row status: `Accepted`, `Rejected`, `Failed`, `TimedOut`, `Cancelled`, `Unsupported`, `Inconclusive`, `Invalid`.
   - Strict conservation invariant: `planned == accepted + rejected + failed + timed_out + cancelled + unsupported + inconclusive + invalid`.
   - Lossless mapping to `environment-lab.receipt.v2` `OutcomeKind`:
     - `Accepted` -> `OutcomeKind::Accepted`
     - `Rejected` -> `OutcomeKind::Rejected`
     - `Failed` -> `OutcomeKind::Failed`
     - `TimedOut` -> `OutcomeKind::TimedOut`
     - `Cancelled` -> `OutcomeKind::Cancelled`
     - `Unsupported` -> `OutcomeKind::Invalid` (with explicit `unsupported` counter preserved in `ConsumerOutcomeCounts` and per-row reason)
     - `Inconclusive` -> `OutcomeKind::Unverified` (never coerced to `Accepted` or `Failed`)
     - `Invalid` -> `OutcomeKind::Invalid`

2. **Local Profile Adapter A (`adapt_and_check_python_sim_row`)**:
   - Validates `rsi-python-sim`-specific requirements: `rust_parity_defer == true`, `comm_mode ∈ {"rules", "disabled"}`, uniform `budget == 58`, non-empty `World` answer witness when `claimed_all_correct == true`.
   - Classifies unsupported `comm_mode` / parity-flag violations as `Unsupported`, missing answer witness on a claimed-success receipt as `Inconclusive`, and delegates valid mapped `RsiEpisodeRecord`s directly to `crate::rsi::check_rsi_episode`.

3. **Local Profile Adapter B (`adapt_and_check_live_rust_row`)**:
   - Validates `rsi-live-rust-eval`-specific requirements: refuses `deterministic_eval == true && transport != "local-process"` as `Unsupported` (matching `crates/swarm-core/src/eval.rs:722`), validates `condition ∈ {"multi-comm", "single-agent"}`, checks `eval.jsonl.identity.json` `episode_hash` binding (including explicit tracking of `4c`'s `timeout_ms: 1000 -> 120000` hash override while preserving invariant `normalized_parent`), and classifies missing `local-trace.jsonl` answer witnesses on `success == true` rows as `Inconclusive`.
   - Adapts Live-Rust's budget semantics (`multi-comm`: `budget = None` unbounded; `single-agent`: `budget = Some(multi.budget_used)`) and runtime timeout (`1000 ms` in `4b`, `120000 ms` in `4c`) into `SealedEpisodeContract` + `RsiEpisodeRecord` and delegates directly to `crate::rsi::check_rsi_episode`.
   - Preserves real `4b` claim disagreements (`budget_used = 10 > budget = 9, budget_exhausted = true, eval.rs success = true` -> `Rejected` / `BudgetExceeded`, `forged_success_detected = true`, `claim_disagreement = true`).
   - Also computes a strict frozen-`1000 ms` projection on `4c` `multi-comm` receipts to quantify the exact timing-scale mismatch (`16/16` episodes have `elapsed_ms ∈ [1153, 3655] > 1000 ms`).

4. **Boundary & Non-Normal Outcome Conformance Suite (`run_adapter_boundary_controls`)**:
   - Exercises all non-normal outcome categories (`rejected`, `failed`, `timed_out`, `cancelled`, `unsupported`, `inconclusive`, `invalid`) through BOTH local adapters, verifying zero silent drops/coercions and exact denominator conservation.

5. **Shared Behavior vs. Incompatible Requirements Matrix (`build_reuse_boundary_assessment`)**:
   - Records structured concrete findings across 6 dimensions (task/identity contract, acceptance predicate, clock & timing scale, budget semantics, peer execution driver, witness/receipt storage), concluding that **adapters stay local** and only the product-neutral receipt/checker/taxonomy/statistics core is shared.

### 3. Imperative CLI Shell (`src/main.rs`)
Preserves `benchmark`, `qualify-rsi-checker`, `export-rsi-tasks`, and `grade-rsi-submission` 100%, and adds:
```sh
environment-lab compare-consumer-profiles [--corpus-dir DIR] [--timing-out FILE] --out NEW_DIRECTORY
```
- Measures live adapter preparation and checking wall-clock overhead per profile via `std::time::Instant` (`parse_us`, `adapt_us`, `check_us`, `total_us`, `bytes_parsed`, `receipts_checked`, `us_per_receipt`).
- Writes 100% deterministic, 2-run byte-identical artifacts to `--out NEW_DIRECTORY`:
  - `comparison.json`
  - `receipts.json`
  - `summary.md`
  - `COMPLETE` (empty marker written last)
- When `--timing-out FILE` is supplied, writes live measured timing provenance (`adapter-timing.json`) to `FILE` cleanly separated from deterministic `--out` artifacts so repeated runs of `--out` remain byte-identical while live timing overhead is genuinely measured and retained.

# Environment Lab Two-Consumer Checked Task Family Comparison (`#4`)

- Overall status: **PASSED**
- Frozen task family: `nontrivial_local_vs_remote` (`two-consumer-nontrivial-v1`, `224` contracts, `1024` executed receipts)
- Pinned upstream source: `OnixResearch/rsi-lab @ 7034de13e8d8db01a24508e6336f1f3012225d6a` (`rwkv-clm-sim/15`)
- Profile A (`rsi-python-sim`): `rwkv_clm_adapter.sim.world.World`, `rust_parity_defer = true`, `timeout_ms = 1000`, `uniform_fixed_58` (`20261122-beyond-rules-r1-val`)
- Profile B (`rsi-live-rust-eval`): `crates/swarm-core/src/eval.rs + python/scripts/sealed_runtime_eval.py`, commit `0736fdc6`, `swarm` binary `0958dffb…`, `triton_pin` `31b2b1ce…` (`0` misses, `0` rewritten), runs `sealed_beyond_rules_r1_det_20261122` (`1000 ms`) + `sealed_beyond_rules_r1_prod_20261122` (`120000 ms`), A/A noise floor `0/32`

## Independently Checked Outcomes Across Both Consumer Profiles

| Profile | Slice | Arm | Cond | Planned | Accepted | Rejected | Failed | Timed Out | Unsupported | Inconclusive | Claimed | Disagreements | Mean Time (ms) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `rsi-python-sim` | `wave_e_val_192` | `root` | `multi` | 192 | 74 | 0 | 24 | 94 | 0 | 0 | 74 | 0 | 143.31 |
| `rsi-python-sim` | `wave_e_val_192` | `root` | `solo` | 192 | 146 | 0 | 43 | 3 | 0 | 0 | 146 | 0 | 541.87 |
| `rsi-python-sim` | `wave_e_val_192` | `binary_child_1` | `multi` | 192 | 140 | 0 | 26 | 26 | 0 | 0 | 140 | 0 | 68.05 |
| `rsi-python-sim` | `wave_e_val_192` | `binary_child_1` | `solo` | 192 | 146 | 0 | 43 | 3 | 0 | 0 | 146 | 0 | 541.87 |
| `rsi-live-rust-eval` | `live_rust_4b_det_16` | `root` | `multi` | 16 | 0 | 0 | 2 | 14 | 0 | 0 | 0 | 0 | 687.56 |
| `rsi-live-rust-eval` | `live_rust_4b_det_16` | `root` | `solo` | 16 | 7 | 1 | 8 | 0 | 0 | 0 | 8 | 1 | 631.88 |
| `rsi-live-rust-eval` | `live_rust_4b_det_16` | `binary_child_1` | `multi` | 16 | 0 | 0 | 1 | 15 | 0 | 0 | 0 | 0 | 959.06 |
| `rsi-live-rust-eval` | `live_rust_4b_det_16` | `binary_child_1` | `solo` | 16 | 9 | 1 | 5 | 1 | 0 | 0 | 10 | 1 | 581.19 |
| `rsi-live-rust-eval` | `live_rust_4c_prod_16` | `root` | `multi` | 16 | 14 | 0 | 2 | 0 | 0 | 0 | 14 | 0 | 2365.56 |
| `rsi-live-rust-eval` | `live_rust_4c_prod_16` | `root` | `solo` | 16 | 10 | 0 | 6 | 0 | 0 | 0 | 10 | 0 | 1200.25 |
| `rsi-live-rust-eval` | `live_rust_4c_prod_16` | `binary_child_1` | `multi` | 16 | 14 | 0 | 2 | 0 | 0 | 0 | 14 | 0 | 1581.38 |
| `rsi-live-rust-eval` | `live_rust_4c_prod_16` | `binary_child_1` | `solo` | 16 | 10 | 0 | 6 | 0 | 0 | 0 | 10 | 0 | 1200.38 |

## Paired Comparisons (`root` vs `binary_child_1`)

| Comparison | Candidate | Baseline | Gains | Losses | Net | Exact p (1-sided) | Stratified p (1-sided) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `profile_a_python_sim_val_multi` | 140/192 (0.7292) | 74/192 (0.3854) | 86 | 20 | +66 | 3.096691e-11 | 3.096691e-11 |
| `profile_a_python_sim_val_solo` | 146/192 (0.7604) | 146/192 (0.7604) | 0 | 0 | +0 | 1.000000e0 | 1.000000e0 |
| `profile_b_live_rust_4b_det_multi` | 0/16 (0.0000) | 0/16 (0.0000) | 0 | 0 | +0 | 1.000000e0 | 1.000000e0 |
| `profile_b_live_rust_4b_det_solo_checked` | 9/16 (0.5625) | 7/16 (0.4375) | 3 | 1 | +2 | 3.125000e-1 | 3.125000e-1 |
| `profile_b_live_rust_4c_prod_multi` | 14/16 (0.8750) | 14/16 (0.8750) | 1 | 1 | +0 | 7.500000e-1 | 7.500000e-1 |
| `profile_b_live_rust_4c_prod_solo` | 10/16 (0.6250) | 10/16 (0.6250) | 0 | 0 | +0 | 1.000000e0 | 1.000000e0 |

## Producer Claim Disagreements Caught by Independent Checker (2)

- `rsi-live-rust-eval` / `live_rust_4b_det_16` / `root` / `solo` / `sim-nt-remote-s2026113213`: producer claimed `success = true`, independent checker classified `rejected` (`budget_exceeded`), `budget_limit = Some(9)`, `budget_used = 10`, `time_ms = 654`.
- `rsi-live-rust-eval` / `live_rust_4b_det_16` / `binary_child_1` / `solo` / `sim-nt-local-s2026113214`: producer claimed `success = true`, independent checker classified `rejected` (`budget_exceeded`), `budget_limit = Some(9)`, `budget_used = 10`, `time_ms = 653`.

## Same-Scenario Cross-Consumer Identity & Timing-Scale Comparison

- Shared scenarios checked in BOTH profiles: `32/32` exact `scenario_id`, `scenario_hash`, and `normalized_parent` matches
- `4c` runtime `timeout_ms: 1000 -> 120000` hash overrides tracked via invariant `normalized_parent`: `16` scenarios
- Profile A (`rsi-python-sim`) on exact same 32 scenarios: `rules.py = 16/32` multi (`32/32` solo), `always_prefer_request = 16/32` multi (`32/32` solo), multi `SimClock` range `16..=36 ms`
- Profile B (`rsi-live-rust-eval`) on exact same 32 scenarios: `4b` (`1000 ms`) multi range `303..=1004 ms` (`14/16` and `15/16` timeouts), `4c` (`120000 ms`) multi range `1153..=3655 ms` (mean latency delta `-784.19 ms` / `-33.15%`)

## Adapter Boundary & Non-Normal Outcome Controls (13/13)

| Control | Profile | Expected | Observed | Status |
| --- | --- | --- | --- | --- |
| `python_sim_clean_accepted` | `rsi-python-sim` | `accepted` | `accepted` | pass |
| `python_sim_unsupported_parity_flag` | `rsi-python-sim` | `unsupported` | `unsupported` | pass |
| `python_sim_inconclusive_missing_witness` | `rsi-python-sim` | `inconclusive` | `inconclusive` | pass |
| `python_sim_forged_success_rejected` | `rsi-python-sim` | `rejected` | `rejected` | pass |
| `python_sim_cancelled_preserved` | `rsi-python-sim` | `cancelled` | `cancelled` | pass |
| `python_sim_crossed_identity_invalid` | `rsi-python-sim` | `invalid` | `invalid` | pass |
| `live_rust_clean_accepted` | `rsi-live-rust-eval` | `accepted` | `accepted` | pass |
| `live_rust_unsupported_det_loopback` | `rsi-live-rust-eval` | `unsupported` | `unsupported` | pass |
| `live_rust_inconclusive_missing_trace` | `rsi-live-rust-eval` | `inconclusive` | `inconclusive` | pass |
| `live_rust_honest_timeout_preserved` | `rsi-live-rust-eval` | `timed_out` | `timed_out` | pass |
| `live_rust_budget_overrun_claim_rejected` | `rsi-live-rust-eval` | `rejected` | `rejected` | pass |
| `live_rust_runtime_error_failed` | `rsi-live-rust-eval` | `failed` | `failed` | pass |
| `live_rust_crossed_episode_hash_invalid` | `rsi-live-rust-eval` | `invalid` | `invalid` | pass |

## Shared Core vs. Incompatible Requirements & Extraction Decision

- Extract shared adapter package: **`false`** (adapters remain local per `#4` where clock, budget, peer-driver, and witness-storage semantics diverge).
- Receipts round-trip verified (`environment-lab.receipt.v2`): **`true`** (`12` receipts).

| Dimension | Class | Profile A (`rsi-python-sim`) | Profile B (`rsi-live-rust-eval`) | Boundary decision |
| --- | --- | --- | --- | --- |
| `task_family_and_identity` | `shared` | rwkv-clm-swarm-scenario v1 (nontrivial_local_vs_remote), scenario_id + scenario_hash + normalized_parent | Exact same rwkv-clm-swarm-scenario v1 format, episode + episode_hash + invariant normalized_parent | Share task contract & identity verification core; track 4c runtime_scenario_hash override locally in Profile B adapter |
| `root_task_acceptance_predicate` | `shared` | World.root_correct: root task DONE, !cancelled, rendered answer contains all expected fact values, within limits | swarm-core eval.rs root task_completed answer contains all expected values (but eval.rs does not fail success on 4b single-agent budget_exhausted) | Share single independent checker src/rsi.rs::check_rsi_episode; strictly reject budget-overrun claims in both profiles |
| `clock_and_timing_scale` | `incompatible` | Logical SimClock (link_ms=2, fetch_ms=2): normal multi finishes in 16-836ms << 1000ms while slow local decoy stalls >1000ms | Live-Rust GPU/IPC clock: normal multi takes 1,153-3,655ms (1.4-1.9s floor), causing 14/16 and 15/16 timeouts at 1000ms (4b) and requiring 120000ms cap (4c) where root survives the 1000ms decoy | Keep clock & timeout interpretation local; never compare raw pass rates across 1000ms SimClock vs 1000ms/120000ms Live-Rust without timing-scale qualification |
| `budget_semantics` | `incompatible` | Uniform fixed budget=58 on both multi and solo | multi-comm budget=null (unbounded); single-agent dynamically inherits budget=multi.budget_used (down to budget=5..9 in 4b early timeouts) | Keep budget mapping local in each profile adapter; never silently coerce null budget to 58 |
| `peer_driver_and_execution_runtime` | `incompatible` | In-process Python World with rules_comm simulated peers, rust_parity_defer=true, pre-embedded served action head | Compiled Rust swarm binary (0958dffb…) with real local-process RWKV teammates and GB10 triton_pin kernel cache | Keep runtime execution and peer driver ownership in RSI Lab; keep Environment Lab adapters strictly local and read-only on source-bound receipts |
| `answer_witness_and_receipt_storage` | `incompatible` | cohort-*/parent.json & child.json store choices + summary outcome; rendered answers require World replay witness | eval.jsonl stores summary counters/latencies; rendered answers live separately in traces/<ep>-<hash>/<cond>/local-trace.jsonl | Keep witness extraction local per profile; classify any claimed-success receipt missing its witness as inconclusive (OutcomeKind::Unverified) |

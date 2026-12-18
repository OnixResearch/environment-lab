# Two-Consumer Checked Task Family Requirements (`#4`)

## Requirement: pinned bounded task family and two named consumer profiles

Environment Lab SHALL pin ONE bounded frozen task family (`nontrivial_local_vs_remote`, `rwkv-clm-sim/15`, `OnixResearch/rsi-lab @ 7034de13e8d8db01a24508e6336f1f3012225d6a`) and TWO named, pinned, actually executed lab consumer profiles:

1. `rsi-python-sim` (`rwkv_clm_adapter.sim.world.World`, `rust_parity_defer = true`, `timeout_ms = 1000`, `budget = 58`, Wave E `20261122-beyond-rules-r1-val` + shared `32`-scenario cross-consumer execution);
2. `rsi-live-rust-eval` (`crates/swarm-core/src/eval.rs @ 0736fdc688bba666522b8135b129aca359d468bb`, compiled `swarm` binary `0958dffb…`, `sealed_runtime_eval.py @ 7034de13…`, `triton_pin` `31b2b1ce…`), covering BOTH the `--deterministic-eval` `1000 ms` timeout-bound population (`4b`: `sealed_beyond_rules_r1_det_20261122`) and the companion production `120000 ms` population (`4c`: `sealed_beyond_rules_r1_prod_20261122`).

### Scenario: manifest content-addressing and zero host-path leakage

Every frozen corpus file under `populations/two-consumer-nontrivial-v1/` SHALL be bound by exact SHA-256 in `manifest.json`, validated under bounded `ParseLimits`, and contain zero local `/home/` filesystem paths.

## Requirement: one qualified checker artifact with explicit local profile adapters

Both `rsi-python-sim` and `rsi-live-rust-eval` execution receipts SHALL be mapped through explicit, profile-local adapters onto Environment Lab's single qualified pure-Rust checker (`src/rsi.rs::check_rsi_episode`), without trusting producer `all_correct` or `success` flags.

### Scenario: complete population conservation and explicit non-normal outcome retention

For every evaluated population slice, `planned` SHALL equal `accepted + rejected + failed + timed_out + cancelled + unsupported + inconclusive + invalid`. Every `accepted`, `rejected`, `failed`, `timed_out`, `cancelled`, `unsupported`, `inconclusive`, and `invalid` row SHALL be explicitly retained in both `ConsumerOutcomeCounts` and versioned `environment-lab.receipt.v2` `OutcomeCounts` with exact denominators.

### Scenario: real Live-Rust budget-overrun claim disagreement detection

When checking `rsi-live-rust-eval` `4b` (`sealed_beyond_rules_r1_det_20261122`), the independent checker SHALL reject the `2` `single-agent` episodes (`baseline / sim-nt-remote-s2026113213` and `candidate / sim-nt-local-s2026113214`) where `budget = 9`, `budget_used = 10`, `budget_exhausted = true`, and `eval.rs` emitted `success = true`, classifying them as `rejected` (`BudgetExceeded`, `claim_disagreement = true`) rather than coercing them to `accepted`.

### Scenario: non-normal adapter boundary conformance

For BOTH `rsi-python-sim` and `rsi-live-rust-eval`, the local adapters SHALL explicitly classify:
- missing independent answer witness on a claimed-success receipt as `inconclusive` (`OutcomeKind::Unverified`);
- incompatible runtime/transport mode (e.g., `rsi-live-rust-eval` `--deterministic-eval` on `loopback`, or `rsi-python-sim` with `rust_parity_defer = false` / unsupported `comm_mode`) as `unsupported`;
- forged-success contract violations as `rejected` (`forged_success_detected = true`);
- crossed scenario/task/candidate identity as `invalid`.

## Requirement: round-trip identity, timing provenance, and honest reuse boundary

Every checked row and emitted `environment-lab.receipt.v2` receipt SHALL preserve exact round-trip task and candidate identity (`scenario_id`, `scenario_hash` / `runtime_scenario_hash`, `normalized_parent`, `candidate_id`, `attempt_id`) and pass `EvaluationReceipt::from_json(&receipt.to_json()) == Ok(receipt)`.

### Scenario: shared behavior vs. incompatible requirements and local adapter retention

The comparison output SHALL explicitly record concrete shared behaviors (extractable product-neutral core) and concrete incompatible requirements (clock/timing-scale `SimClock` vs. Live-Rust GPU/IPC `1.4–1.9s` floor, budget policy divergence, peer driver divergence, witness storage divergence, `4c` timeout-override hash shift), keeping profile adapters local where requirements diverge.

### Scenario: measured adapter overhead and deterministic CLI publication

Running `environment-lab compare-consumer-profiles --out NEW_DIRECTORY` twice SHALL produce byte-identical artifacts (`comparison.json`, `receipts.json`, `summary.md`, empty `COMPLETE` marker written last), refuse existing `--out` directories, and record genuine measured adapter preparation and checking overhead (`parse_us`, `adapt_us`, `check_us`, `total_us`) when `--timing-out FILE` is supplied, alongside deterministic upstream execution timing provenance. All pre-existing CLI subcommands and tests SHALL remain `100%` intact.

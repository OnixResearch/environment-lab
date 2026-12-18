# Two-Consumer Checked Task Family Evidence (`#4`)

Executed with pinned Rust `1.85.1` (`nix (Nix) 2.36.0` on `x86_64-linux`). [manifest.json](manifest.json) binds exact source, frozen corpus, and retained evidence artifact SHA-256 digests.

## Observed validation

| Check | Observed result |
| --- | --- |
| `cargo fmt --all -- --check` | Passed |
| `cargo clippy --locked --all-targets -- -D warnings` | Passed (0 warnings) |
| `cargo test --locked --all-targets` | 28 passed (10 seed + 3 core unit + 9 RSI protected evaluator + 6 two-consumer checked task-family tests) |
| `cargo test --locked --doc` | Passed |
| `nix flake check --no-update-lock-file --option builders ""` (`x86_64-linux`) | Passed (`package-and-tests` and `rust-quality`) |
| Two repeated `compare-consumer-profiles` runs (`--release`) | All 4 emitted artifacts (`comparison.json`, `receipts.json`, `summary.md`, `COMPLETE`) byte-identical (`diff -ru` exit 0) |

## Two-consumer summary

- Frozen task family: `nontrivial_local_vs_remote` (`populations/two-consumer-nontrivial-v1/`, `224` contracts, `1,024` executed receipts pinned to `OnixResearch/rsi-lab @ 7034de13e8d8db01a24508e6336f1f3012225d6a`, generator `rwkv-clm-sim/15`), checked through Environment Lab's single qualified pure-Rust checker (`src/rsi.rs::check_rsi_episode`).
- **Profile A (`rsi-python-sim`)**: `rwkv_clm_adapter.sim.world.World` (`rust_parity_defer = true`, `timeout_ms = 1000`, uniform `budget = 58`, Wave E `20261122-beyond-rules-r1-val`):
  - Multi: `root = 74/192` -> `binary_child_1 = 140/192` (`+86/-20 = +66`, `stratified_exact_p = 3.0967e-11`, `0` claim disagreements, `SimClock` mean `143.31 -> 68.05 ms`).
  - Solo: `root = 146/192` -> `binary_child_1 = 146/192` (`0/0` drift, `0` claim disagreements).
  - Shared 32-scenario suite (`16` `4b` + `16` `4c`): `rules.py = 16/32` multi / `32/32` solo and `always_prefer_request = 16/32` multi / `32/32` solo in `16–36 ms`, `32/32` exact `scenario_id`/`scenario_hash`/`normalized_parent` matches with Profile B.
- **Profile B (`rsi-live-rust-eval`)**: `crates/swarm-core/src/eval.rs @ 0736fdc688bba666522b8135b129aca359d468bb` (`swarm` binary `0958dffb…`) + `python/scripts/sealed_runtime_eval.py @ 7034de13…` (`triton_pin` `31b2b1ce…`, `0` misses, `0` rewritten; A/A noise floor `0/32`):
  - `4b` (`--deterministic-eval`, `timeout_ms = 1000`, `16` scenarios): multi `0 -> 0/16` (`14` vs `15` timeouts due to Live-Rust `1.4–1.9 s` GPU/IPC floor vs `1,000 ms` timeout, while `binary_child_1` transferred `request_information` routing on `7/8` `remote_needed` tasks vs `0/8` for `root`). On `single-agent`, Environment Lab's independent checker caught **2 real `eval.rs` budget-overrun claim disagreements** (`root / sim-nt-remote-s2026113213` and `binary_child_1 / sim-nt-local-s2026113214`, both `budget = 9, budget_used = 10, budget_exhausted = true, eval.rs success = true` -> independently classified `rejected` / `budget_exceeded`), shifting verified `4b` solo from producer `8 -> 10/16` to independently verified `7 -> 9/16` (`+3/-1`).
  - `4c` (production wall-clock, `timeout_ms = 120000`, `16` scenarios): multi `14 -> 14/16` (`+1/-1`, `0` timeouts, mean latency `2,365.56 -> 1,581.38 ms`, `-784.19 ms` / `-33.15%`, with `16/16` episodes exceeding the frozen `1,000 ms` floor and `16/16` `episode_hash` timeout-override shifts tracked via invariant `normalized_parent`), solo `10 -> 10/16` (`0/0` drift, `0` claim disagreements).
- **Non-normal outcome retention & adapter boundary controls**: `13/13` passed across BOTH local profile adapters, exercising `accepted`, `rejected`, `failed`, `timed_out`, `cancelled`, `unsupported`, `inconclusive`, and `invalid` with `100%` population conservation (`planned == accounted`) and `12/12` `environment-lab.receipt.v2` round-trip verification.
- **Live measured adapter overhead (`--release`, `x86_64-linux`, `std::time::Instant`)**: see [adapter-timing.json](adapter-timing.json) — `contracts_parse = 1,508 µs`, `rsi-python-sim = 10,703 µs` (`896` receipts, `11.95 µs/receipt`), `rsi-live-rust-eval = 1,452 µs` (`128` receipts, `11.34 µs/receipt`), `boundary_controls = 22 µs`.
- **Reuse boundary decision (`#4`)**: `extract_shared_adapter_package = false`. Both profile adapters remain local because clock scale, budget policy, peer execution drivers, and answer witness storage diverge materially; only the product-neutral receipt, independent checker, outcome taxonomy, and exact paired statistics core is shared.

## Retained artifacts and trust boundary

- [comparison.json](comparison.json) — deterministic machine-readable two-consumer comparison report.
- [receipts.json](receipts.json) — 12 round-trip-verified `environment-lab.receipt.v2` receipts covering every profile arm and slice.
- [summary.md](summary.md) — human-readable comparison summary.
- [adapter-timing.json](adapter-timing.json) — live monotonic-clock adapter preparation and checking overhead measurement on `x86_64-linux`.
- [manifest.json](manifest.json) — exact SHA-256 digests of all source, corpus, and evidence artifacts.
- `COMPLETE` — empty marker created last after all artifacts finished.

This evidence demonstrates bounded, source-bound two-consumer checking across two distinct RSI Lab consumer runtimes (`rsi-python-sim` and `rsi-live-rust-eval`) and local deterministic repeatability on `x86_64-linux`. It does not execute live GPU inference inside Environment Lab, copy a compiler/proof runner, or claim completed Compiler Lab / Noble MM0 integration.

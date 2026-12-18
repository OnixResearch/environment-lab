# Protected Single-Use External Lockbox v2 (`envlab-nontrivial-lockbox-v2`)

## Why

`envlab-nontrivial-lockbox-v1` (cohort seeds `382199201..382199208`) was single-use consumed during Wave F (`populations/envlab-nontrivial-lockbox-v1/lockbox_ledger.json`, `status = "consumed"`, `binary_child_1` vs `root` `76 -> 139/192`), and any second evaluation against v1 is permanently refused. To blindly grade Gen-2 `binary_child_2` (`5584fa80`, `rank = 12`) alongside `root` and `binary_child_1` (`0836057f`) via `OnixResearch/rsi-lab`'s pure-Rust `rsi-run` binary without reusing any prior training, validation, or lockbox episodes, Environment Lab needs a fresh, disjoint, cryptographically committed single-use external lockbox population **`envlab-nontrivial-lockbox-v2`**.

## Hypothesis and Comparison Structure

- **Hypothesis**: Freezing a fresh `8 x 24 = 192` `nontrivial_local_vs_remote` population (`envlab-nontrivial-lockbox-v2`, cohort seeds `482199201..482199208`, `rust_parity_defer = true`) under the exact `environment-lab` v1 schemas, SHA-256 content addressing, stripped public export (`expected: {}`), sealed ground-truth separation, and an explicit pre-consumption `lockbox_ledger.json` (`status = "sealed"`) enables blind single-use external grading with:
  1. `0` `normalized_parent` and `0` `scenario_id` overlap against both `envlab-nontrivial-lockbox-v1` (`192` episodes) and `rsi-lab`'s `weight_compiler_exclusions_v63.json` (`16,894` normalized parents),
  2. exact balanced baselines (`rules` = `96/192` multi [`96/96` `local_needed`, `0/96` `remote_needed`], `always_prefer_request` = `96/192` multi [`0/96` `local_needed`, `96/96` `remote_needed`], both `192/192` solo),
  3. full independent checker qualification (`qualify-rsi-checker`, 0 false accepts/rejects, all adversarial controls passed, all mutants killed), and
  4. atomic single-use transition from `status = "sealed"` to `status = "consumed"` on first valid grading and hard refusal (`rc != 0`) on any second or renamed replay, while leaving the committed `populations/envlab-nontrivial-lockbox-v2/lockbox_ledger.json` sealed (`status = "sealed"`) until Wave H consumes it.
- **Baseline**: `envlab-nontrivial-lockbox-v1` (spent, `status = "consumed"`, untouched) and the existing `route-contracts-v1` and RSI protected evaluator implementation (`HEAD = 566140e7`).
- **Common inputs**: Same `nontrivial_local_vs_remote` generator (`rwkv-clm-sim/15`, pinned `OnixResearch/rsi-lab @ 8948b339cef809ab329aa8d6fe97968ffa9f9678`), `timeout_ms = 1000`, uniform `budget = 58`, `max_events = 4096`, `rust_parity_defer = true`, and exact same pure-Rust independent checker (`src/rsi.rs`).
- **Changed factor**: Fresh disjoint cohort seeds `482199201..482199208`, distinct `scenario_id` namespace (`envlab-nt2-c{c}-e{e:02}`), disjointness verification against `v1` + `weight_compiler_exclusions_v63.json`, and explicit `status = "sealed"` pre-consumption state support in `LockboxLedger` with tamper protection against un-consuming spent entries.

## Metric Meanings, Bounds, and Limitations

- **Outcome taxonomy & paired statistics**: Identical to `rsi-protected-evaluator` (8 disjoint outcome states, exact denominators `planned == sum(counts)`, exact McNemar/one-sided binomial, stratified exact convolution, and cohort sign-flip permutation `p`-values).
- **Finite bounds**: `max_payload_bytes = 4 MiB`, `max_depth = 16`, `timeout_ms = 1000`, `budget = 58`, `max_events = 4096`, zero external Rust crate dependencies (`#![forbid(unsafe_code)]`).
- **Trust-boundary limitations**: Same-repository `protected/envlab-nontrivial-lockbox-v2/` provides artifact/API separation, export/verdict leakage firewalls, and single-use ledger enforcement, not host/process secrecy if a caller reads the repo directly. Operators requiring cryptographic/host secrecy must keep `--sealed-dir` on an evaluator-only host.

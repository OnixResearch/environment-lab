# Protected Single-Use External Lockbox v3 (`envlab-nontrivial-lockbox-v3`)

## Why

`envlab-nontrivial-lockbox-v1` (`382199201..382199208`) and `envlab-nontrivial-lockbox-v2` (`482199201..482199208`) have both been consumed (`status = "consumed"`), so any further evaluation against them is permanently refused. Wave J needs a fresh, disjoint, content-addressed single-use external lockbox **`envlab-nontrivial-lockbox-v3`** for blind `nontrivial_local_vs_remote` grading of a continual multi-task candidate without reusing any prior training, validation or lockbox episode.

## Hypothesis and Comparison Structure

- **Hypothesis**: Freezing a fresh `8 x 24 = 192` population (cohort seeds `582199201..=582199208`, `rust_parity_defer = true`) under the unchanged v1/v2 schemas, SHA-256 content addressing, stripped public export (`expected: {}`), sealed ground-truth separation and a committed pre-consumption ledger (`status = "sealed"`) enables blind single-use grading with:
  1. `0` `normalized_parent` overlap against `weight_compiler_exclusions_v64.json` (`17,086` IDs) and `0` `normalized_parent` / `scenario_id` / `scenario_hash` overlap against the lockbox v1 and v2 manifests,
  2. exact balanced baselines (`rules` = `96/192` multi [`96/96` `local_needed`, `0/96` `remote_needed`], `always_prefer_request` = `96/192` multi [`0/96` `local_needed`, `96/96` `remote_needed`], both `192/192` solo),
  3. passing independent checker qualification (`qualify-rsi-checker --population-dir/--sealed-dir`), and
  4. single-use `sealed -> consumed` transition on first valid grading of a temporary ledger copy with hard refusal (`rc = 1`) of any replay.
- **Baseline**: spent lockboxes v1/v2 (untouched) and the existing RSI protected evaluator in `src/rsi.rs` (no code change).
- **Common inputs**: same generator (`rwkv-clm-sim/15`, pinned `OnixResearch/rsi-lab @ 8948b339cef809ab329aa8d6fe97968ffa9f9678`), `timeout_ms = 1000`, `budget = 58`, `max_events = 4096`, same pure-Rust checker.
- **Changed factor**: cohort seeds `582199201..=582199208`, `scenario_id` namespace `envlab-nt3-c{c}-e{e:02}`, and a disjointness audit that adds `scenario_hash` and the v2 manifest to the excluded sources.

## Metric Meanings, Bounds, and Limitations

- Overlap counts are exact set intersections over recorded identifiers; they establish identifier disjointness, not semantic dissimilarity.
- Baselines are reference outcomes of two fixed policies on this population, recomputed independently by the checker; they are not a capability estimate.
- The generator ran outside this repository (an `rsi-sim` build of the pinned producer plus a scratch CPU evaluator); before generating v3 the same generator reproduced all five v2 artifacts (`manifest.json`, `public_tasks.json`, `lockbox_ledger.json` as sealed, `sealed_contracts.json`, `reference_traces.json`) byte-for-byte.
- The committed v3 ledger stays `status = "sealed"` until the single Wave J consumption.

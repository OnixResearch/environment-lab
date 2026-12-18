# Design: RSI Protected Evaluator and Single-Use Lockbox

## Architecture: Pure Core vs. Explicit Imperative Shell

All dependencies remain zero (pure Rust std, `unsafe_code = "forbid"`, Rust 1.85.1, offline/locked Cargo and Nix builds):

### Pure Rust Core (`src/`)
1. `src/sha256.rs` — Pure-Rust FIPS 180-4 SHA-256 for deterministic content digests, manifest verification, receipt hashing, and consumption-ledger binding.
2. `src/json.rs` — Strict, bounded JSON parser and canonical serializer:
   - Enforces `ParseLimits { max_bytes, max_depth, max_array_len, max_object_keys, max_total_nodes }`.
   - Rejects duplicate keys in any object, non-standard floats (`NaN`, `Infinity`, `-Infinity`), non-RFC-8259 syntax, and trailing non-whitespace bytes.
3. `src/receipt.rs` (`#1`) — Versioned interchange receipts (`schema_version = "environment-lab.receipt.v2"`) with:
   - Explicit `TrustBoundary` variants (`pure_same_process`, `owner_receipt_source_bound`, `sealed_protected_lockbox`, `independent_reference_verified`, `unverified_claim`).
   - Full disjoint 8-state `OutcomeKind` (`accepted`, `rejected`, `failed`, `timed_out`, `cancelled`, `invalid`, `unverified`, `unknown`) and `OutcomeCounts` verifying `total() == planned`.
   - Producer and consumer revision pins (`OnixResearch/rsi-lab @ 8948b339cef809ab329aa8d6fe97968ffa9f9678`, `OnixResearch/environment-lab`), `EffectiveLimits`, `ObservationActionSchema`, `AcceptanceContract`, and a `route-contracts-v1` receipt round-trip helper.
4. `src/stats.rs` — Pure-Rust exact paired statistics matching `rsi-lab/editgate/campaign_stats.py`:
   - Overflow-free `O(d^2)` exact binomial tail (`P(Binomial(d, 0.5) >= k)`) and exact within-cohort stratified convolution over discordant counts `(g_c, l_c)`.
   - Exact cohort-level sign-flip permutation `p`-value (`2^C` enumeration for `C <= 20`).
   - Zero-discordant edge case explicitly returns `p = 1.0`.
5. `src/rsi.rs` (`#2`, `#3`, `#5`, `#10`) — Pure-Rust RSI protected population model, independent episode checker, adversarial qualification corpus, named mutation harness, single-use lockbox ledger logic, and aggregate-only output envelope + leakage firewall:
   - **Independent Checker**: Verifies structural validity, exact identity binding (`population_id`, `scenario_id`, `cohort_index`, `episode_index`, `condition`, `seed`, `task_generation`, `attempt_id`, `scenario_hash`, `normalized_parent`), resource/execution bounds (`!event_cap_hit`, `!budget_exhausted`, `budget_used <= budget`, `time_ms <= timeout_ms`, `events_ingested <= max_events`), and sealed root-task contract (`id`, expected `assignee`, `!cancelled`, `completions >= 1`, `answer` present and containing every sealed expected fact value).
   - **Never trusts producer claim**: `claimed_all_correct == true` on any contract violation sets `forged_success_detected = true` and yields `OutcomeKind::Rejected`. `claimed_all_correct == false` on a valid episode still yields `OutcomeKind::Accepted` with `claim_disagreement = true`.
   - **Independent Route Reference Cross-Check (`#2`)**: Exhaustive bounded path enumerator/verifier cross-checks the seed `check()` function on `route-contracts-v1` + adversarial route corpus + named route checker mutants.
   - **Leakage Firewall (`#5`)**: Before emitting either `export-rsi-tasks` or `grade-rsi-submission` artifacts, pure-Rust validators assert:
     - `export-rsi-tasks`: every task has `"expected": {}`, zero sealed fields exist.
     - `grade-rsi-submission`: aggregate envelope contains ONLY per-cohort/per-subregime/overall paired counts, exact denominators, exact paired `p`-values, outcome-taxonomy counts, and provenance digests — zero trajectories, zero rendered answers, zero expected fact strings, zero per-episode ground-truth arrays, zero checker internals.

### Imperative CLI & Filesystem Shell (`src/main.rs`)
Preserves `environment-lab benchmark --out NEW_DIRECTORY` identically, and adds:
- `environment-lab qualify-rsi-checker [--population-dir DIR] [--sealed-dir DIR] --out NEW_DIRECTORY`
- `environment-lab export-rsi-tasks [--population-dir DIR] --out NEW_DIRECTORY`
- `environment-lab grade-rsi-submission --submission PATH --lockbox-ledger PATH [--population-dir DIR] [--sealed-dir DIR] [--timestamp RFC3339_UTC] --out NEW_DIRECTORY`

All commands refuse existing `--out` directories, require existing parent directories, validate all inputs and digests before creating `--out`, write all artifacts cleanly, and create the empty `COMPLETE` marker last.

## Protected Population Layout (`envlab-nontrivial-lockbox-v1`)

- `populations/envlab-nontrivial-lockbox-v1/manifest.json` — Publicly inspectable population manifest: pinned `rsi-lab` revision (`8948b339...`), `8 x 24 = 192` cohort seeds `382199201..382199208`, disjointness audit (`0` overlaps vs. `15,131` excluded normalized parents), published `rules.py` (`96/192` multi, `192/192` solo) and `always_prefer_request` (`96/192` multi, `192/192` solo) baselines, per-episode digests (`scenario_hash`, `normalized_parent`, `public_task_sha256`, `sealed_contract_sha256`), and file-level SHA-256 digests. Contains zero expected answers.
- `populations/envlab-nontrivial-lockbox-v1/public_tasks.json` — Complete 192 public scenarios exported to `rsi-lab` with every task's `"expected"` stripped to `{}`. Verified valid under `rsi-lab`'s `validate_scenario` and identical under `World` execution.
- `protected/envlab-nontrivial-lockbox-v1/sealed_contracts.json` — Strictly separated ground-truth contracts (expected fact values, root task IDs, multi/solo assignees, limits, and sealed `rules.py` / `always_prefer_request` per-episode reference pass vectors).
- `protected/envlab-nontrivial-lockbox-v1/reference_traces.json` — Captured clean `rules.py` and `always_prefer_request` episode outcome records (`multi` and `solo` across all 192 episodes) from `rsi-lab @ 8948b339` for independent checker qualification (`#2`).

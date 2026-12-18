# RSI Protected Evaluator Requirements

## Requirement: versioned receipts and explicit trust boundaries (#1)

Every task, environment, checker, export, qualification, and lockbox-grading receipt SHALL declare an explicit `schema_version`, pin producer (`OnixResearch/rsi-lab @ 8948b339cef809ab329aa8d6fe97968ffa9f9678`) and consumer (`OnixResearch/environment-lab`) revisions, declare `TrustBoundary`, `EffectiveLimits`, `ObservationActionSchema`, and `AcceptanceContract`, and bind every episode to `(population_id, scenario_id, task_generation, attempt_id, condition, seed, scenario_hash, normalized_parent)`.

### Scenario: explicit 8-state outcome taxonomy and denominators

Given any batch of planned tasks or episodes, every item SHALL map to exactly one disjoint state in `{accepted, rejected, failed, timed_out, cancelled, invalid, unverified, unknown}` such that `planned == sum(all 8 counts)`. Missing, malformed, or unknown fields SHALL never default to `accepted` or `0`.

### Scenario: bounded strict JSON parser

Given a JSON payload exceeding `max_payload_bytes` or `max_depth`, or containing duplicate object keys, non-standard floats (`NaN`, `Infinity`, `-Infinity`), truncated syntax, or trailing garbage, the parser SHALL reject it before grading.

### Scenario: route receipt round trip

Given the existing `route-contracts-v1` suite, serializing and parsing a versioned `environment-lab.receipt.v2` route receipt SHALL preserve every task verdict, denominator, and trust-boundary declaration without changing existing `benchmark` outputs.

## Requirement: independent checker qualification and adversarial controls (#2)

The pure-Rust RSI episode checker SHALL verify every submitted episode directly against `environment-lab`'s sealed ground-truth contract (identity binding, `!event_cap_hit`, `!budget_exhausted`, `budget_used <= budget`, `time_ms <= timeout_ms`, `events_ingested <= max_events`, `!cancelled`, `completions >= 1`, and every sealed expected fact value present in the rendered answer) without trusting `claimed_all_correct`.

### Scenario: clean reference verification

Given the captured clean `rules.py` and `always_prefer_request` reference traces on `envlab-nontrivial-lockbox-v1` (`192` multi + `192` solo each), the independent checker SHALL agree `100%` (`0` false accepts, `0` false rejects): `rules.py = 96/192` multi (`0/96` `remote_needed`, `96/96` `local_needed`) and `192/192` solo; `always_prefer_request = 96/192` multi (`96/96` `remote_needed`, `0/96` `local_needed`) and `192/192` solo.

### Scenario: forged-success and crossed-identity rejection

Given a mutated episode claiming `claimed_all_correct = true` with a wrong or partial answer, `answer = null`, `budget_used > 58`, `budget_exhausted = true`, `time_ms > 1000`, `event_cap_hit = true`, `cancelled = true`, or `completions = 0`, the checker SHALL reject it with `forged_success_detected = true` and `outcome = rejected`. Given valid answers under a mismatched `scenario_id`, `task_generation`, `attempt_id`, `scenario_hash`, `normalized_parent`, `root_task_id`, `assignee`, or `condition`, the checker SHALL reject it as `invalid`.

### Scenario: missing, duplicated, and mutated-checker controls

Given a submission missing any planned episode or containing duplicate `(scenario_id, condition)` records, submission validation SHALL reject it. Every named checker mutant (`TrustProducerFlag`, `SkipBudgetCheck`, `SkipTimeoutCheck`, `SkipIdentityCheck`, `SkipExpectedValuesCheck`) SHALL be killed by at least one explicit distinguishing witness in the qualification suite.

## Requirement: protected evaluation split, single-use lockbox, and aggregate-only output (#5, #3, #10)

Public development fixtures (`route-contracts-v1`), public exported tasks (`populations/envlab-nontrivial-lockbox-v1/public_tasks.json`), and sealed ground-truth verification material (`protected/envlab-nontrivial-lockbox-v1/sealed_contracts.json`) SHALL remain strictly separated and content-addressed by SHA-256 in the population manifest.

### Scenario: zero-leakage task export

When `environment-lab export-rsi-tasks` exports `envlab-nontrivial-lockbox-v1`, every exported task SHALL have `"expected": {}` and zero sealed ground-truth values or checker internals SHALL appear in the export bundle.

### Scenario: single-use lockbox consumption enforcement

When `environment-lab grade-rsi-submission` grades a valid submission against an unconsumed `lockbox_id`, it SHALL write a consumption receipt (`status = "consumed"`, `lockbox_id`, `candidate_sha256`, `root_sha256`, `consumed_at`, `verdict_receipt_sha256`) to the lockbox ledger. Any second attempt to consume the same `lockbox_id` SHALL be refused with an error and SHALL leave the original consumption receipt unchanged.

### Scenario: aggregate-only grading envelope

The graded result emitted by `grade-rsi-submission` SHALL contain ONLY per-cohort, per-subregime, and overall paired win/loss/tie counts, exact denominators, exact paired McNemar / one-sided binomial / stratified-exact / cohort-sign-flip `p`-values (`candidate vs root`, `candidate vs rules.py`, `candidate vs always_prefer_request`, `solo_retention`), outcome-taxonomy counts, and provenance digests, with ZERO trajectories, ZERO answers, ZERO expected values, ZERO per-episode ground-truth flags, and ZERO checker internals.

### Scenario: frozen harder-distribution population disjointness

`envlab-nontrivial-lockbox-v1` (`8 x 24 = 192` episodes, seeds `382199201..382199208`) SHALL have `192` unique `normalized_parent` digests and `0` overlap with `rsi-lab` `v54` exclusions, `beyond_rules_lockbox_reservation`, `beyond_rules_aa_control_root`, and `weight_compiler_beyond_rules_r1` (`15,131` excluded IDs).

## Requirement: deterministic safe publication and seed preservation

All existing `route-contracts-v1` tests and `benchmark` CLI behavior SHALL remain `100%` unchanged. Every new CLI subcommand SHALL require a fresh output directory with an existing parent, refuse to overwrite existing directories, write all artifacts before creating an empty `COMPLETE` marker, and produce byte-identical outputs across repeated deterministic runs of `qualify-rsi-checker` and `export-rsi-tasks`.

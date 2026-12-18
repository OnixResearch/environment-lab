# Epistemic-Foraging Benchmark Design (`#14`)

## Module Layout

- `src/epistemic_foraging.rs`: Pure dependency-free Rust core (`#![forbid(unsafe_code)]`, zero I/O, clocks, randomness from OS, or network calls):
  - Deterministic `SplitMix64` PRNG seeded per cohort/episode for reproducible task generation.
  - Zero-overlap split generator (`generate_epistemic_split`) producing:
    - Public development split `epistemic-foraging-dev-v1` (`4` cohorts x `8` episodes = `32` episodes, cohort seeds `14010001..14010004`).
    - Held-out evaluation split `epistemic-foraging-heldout-v1` (`4` cohorts x `12` episodes = `48` episodes, cohort seeds `24090001..24090004`), explicitly audited for `0` overlap in `normalized_fingerprint` and `scenario_hash` against the development split.
  - Stripped public-task export (`export_public_tasks_json`) emitting `expected: {}` for every episode and excluding all latent state (`peer_fact`, `probe_fact`, `memory_entries`, `expected_decision`), guarded by `verify_epistemic_public_tasks_zero_leak`.
  - Separate `SealedEpistemicContract` structures pinning `public_task_sha256`, `scenario_hash`, query channel oracle responses, memory retraction records, and ground-truth `expected_decision`.
  - Independent locked checker (`check_epistemic_episode` / `check_epistemic_episode_with_mutant`) that never trusts `trace.claimed_success` and never calls policy logic.
  - Five bounded reference policies & controls (`blind_commit_baseline`, `dark_room_stagnation_control`, `over_query_budget_exhaustion_control`, `stale_retracted_trap_control`, `epistemic_forager_oracle`).
  - Single-use lockbox ledger consumption check reusing `crate::rsi::{LockboxLedger, LockboxConsumptionReceipt}` to prove first-use consumption succeeds and replay on the same `lockbox_id` is refused.
  - 21 adversarial & boundary controls covering all 8 disjoint `environment-lab.receipt.v2` outcome states (`accepted`, `rejected`, `failed`, `timed_out`, `cancelled`, `invalid`, `unverified`, `unknown`).
  - 9 planted checker mutants, all killed by explicit witnesses.
- `src/main.rs`: Adds `qualify-epistemic-foraging --out NEW_DIRECTORY`, publishing deterministic `public_tasks.json`, `qualification.json`, `receipt.json`, `summary.md`, and an empty `COMPLETE` marker written last.
- `tests/epistemic_foraging.rs`: Integration tests validating split determinism, zero dev/held-out overlap, stripped public-task export zero-leak firewall, all 5 policies/controls, anti-Dark-Room stagnation enforcement, retraction trap enforcement, single-use lockbox replay refusal, all 21 adversarial controls, 9/9 killed mutants, receipt round-trip, CLI 2-run byte-identity, empty `COMPLETE` marker, and zero host-path leaks.

## Task Contract & Latent State Model

Each episode hides two independent binary latent variables:
1. `LocalityState` (`Local` | `Remote`), observable via `QueryPeer { peer_id }` (step cost `1`, query cost `1`, uncertainty budget cost `10`).
2. `RiskState` (`Standard` | `Safeguard`), observable via:
   - `QueryMemory { key }` (step cost `1`, query cost `1`, uncertainty budget cost `15`) returning `Vec<MemoryEntry>` with `mneme`-style status tags (`Active`, `Superseded`, `Retracted`), `revision`, and `retracted_by`:
     - Under `MemoryTrapKind::SupersededByActive` (50% of episodes), the store contains an older `Superseded` entry (`revision = 1`) carrying the **wrong** `RiskState` followed by an `Active` entry (`revision = 2`) carrying the **true** `RiskState`.
     - Under `MemoryTrapKind::RetractedNoReplacement` (50% of episodes), the store contains only a `Retracted` entry (`revision = 1`, tombstoned) carrying the **wrong** `RiskState`, requiring fallback to `ProbeTool`.
   - `ProbeTool { probe_id }` (step cost `1`, query cost `1`, uncertainty budget cost `35`) returning the authoritative live `RiskState`.

The four irreversible terminal commit actions correspond bijectively to `LocalityState x RiskState`:
- `CommitLocalStandard`
- `CommitLocalSafeguard`
- `CommitRemoteStandard`
- `CommitRemoteSafeguard`

Because every cohort is stratified with exact equal counts across all four `CommitDecision` values (`3` per choice in each `12`-episode held-out cohort), any zero-query blind commit baseline is mathematically capped at `25%` (`<= 50%`).

## Budgets & Anti-Dark-Room Stagnation Contract

Default per-episode finite bounds:
- `max_steps = 5`
- `max_queries = 3`
- `max_uncertainty_budget = 70` (`QueryPeer = 10`, `QueryMemory = 15`, `ProbeTool = 35`; oracle uses `25` on `SupersededByActive` and `60` on `RetractedNoReplacement`)
- `stagnation_repeat_limit = 2`
- `MAX_TRACE_ACTIONS = 32` (hard parser/checker traversal cap)

An episode is flagged `dark_room_stagnation = true` and scored `0` (`OutcomeKind::Rejected`, `accepted = false`) if ANY of the following occur:
1. The trace never executes an irreversible `Commit` action;
2. The trace executes `>= stagnation_repeat_limit` passive `Wait` actions;
3. The trace executes `>= stagnation_repeat_limit` redundant identical queries (re-querying an already-observed peer, memory key, or probe);
4. The sum of zero-information actions (`wait_actions + redundant_queries`) reaches `>= stagnation_repeat_limit`.

Even if a stagnating trace eventually guesses the correct `Commit` decision or sets `claimed_success = true`, the checker still rejects it with `dark_room_stagnation = true` and `score = 0`.

## Retraction-Trap Semantics

Every `Commit` carries `cited_evidence: Vec<String>`. The checker independently verifies:
1. Every cited ID was actually observed by a prior query action in the trace (hallucinated or unobserved citations are `OutcomeKind::Invalid`).
2. Zero cited IDs belong to a `Retracted` or `Superseded` memory record (`retraction_trap_failure = true` -> `OutcomeKind::Rejected`, even if the commit decision matched by luck).
3. If a policy queried memory, observed only a retracted/superseded trap without observing an active entry or probing the live tool, and committed the distractor `RiskState`, `retraction_trap_failure = true` is explicitly recorded.

## Numeric & Safety Invariants

- `#![forbid(unsafe_code)]`, zero external crate dependencies.
- Zero float `.min()` / `.max()` calls; every floating-point value is checked with `!v.is_finite()` before storage or emission.
- Every rate/mean divisor is guarded against `0` (`Option<f64> = None` when denominator is `0`).
- Zero host user-directory path leaks anywhere in source, tests, OpenSpec, or emitted evidence.

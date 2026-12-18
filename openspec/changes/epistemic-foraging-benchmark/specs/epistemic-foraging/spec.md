# Epistemic-Foraging Benchmark Requirements (`#14`)

## Requirement: deterministic hidden-state epistemic-foraging task family with held-out zero-overlap splits

Environment Lab SHALL provide a deterministic, seeded hidden-state task family (`epistemic-foraging-v1`) supporting distinct development and held-out splits with audited `0` fingerprint/hash overlap. Every episode SHALL define an irreversible `Commit` action whose blind-commit baseline succeeds on at most `50%` of episodes, while bounded costly information-gathering actions (`QueryPeer`, `QueryMemory`, `ProbeTool`) reveal the latent state required to succeed within strict step, query, and uncertainty budgets.

## Requirement: stripped public-task export and sealed contract separation

Public task exports (`public_tasks.json`) SHALL strip all ground-truth expected fields to `expected: {}` and exclude latent peer facts, live probe facts, memory oracle entries, and expected decisions. A zero-leak firewall SHALL verify every public export against its split manifest and reject any non-empty `expected` map or leaked latent key. Sealed contracts SHALL be held separately and single-use lockbox ledger consumption SHALL refuse any second evaluation against the same `lockbox_id`.

## Requirement: independent locked checker with anti-Dark-Room stagnation and retraction enforcement

An independent pure-Rust checker SHALL validate episode traces solely against sealed contracts without trusting `claimed_success`:
- Passive wait loops, redundant zero-information repeat-query loops, or missing irreversible commits SHALL be flagged `dark_room_stagnation: true` and scored `0` (`OutcomeKind::Rejected`), even if the trace eventually commits the right decision;
- Exceeding step, epistemic query, or uncertainty budgets SHALL be rejected with `budget_violation: true`;
- Trusting or citing a `Retracted` or `Superseded` memory record SHALL be rejected with `retraction_trap_failure: true`;
- Unobserved or malformed handles, post-commit actions, duplicate commits, and mismatched scenario hashes/generations SHALL be classified `OutcomeKind::Invalid`;
- Timeouts, cancellations, execution failures, nondeterministic replays, and unavailable external memory/tool runtimes SHALL be preserved across all 8 disjoint `environment-lab.receipt.v2` outcome states and SHALL NEVER collapse to `accepted` or `0`.

## Requirement: policy, control, and mutant-killing qualification

Qualification SHALL execute and independently check all five policies (`blind_commit_baseline`, `dark_room_stagnation_control`, `over_query_budget_exhaustion_control`, `stale_retracted_trap_control`, `epistemic_forager_oracle`), verify exact paired statistical dominance of the oracle over the blind baseline, execute adversarial negative controls covering all failure modes, and kill every planted checker mutant (including mutants ignoring Dark-Room stagnation, query/step/uncertainty budgets, retracted sources, commit correctness, claimed-success forgery, scenario-hash binding, and public-export `expected` leaks).

## Requirement: honest metrics and engineering-only agency framing

Reported metrics SHALL include exact denominators for accepted-task rate, dark-room stagnation rate, budget violations, retraction-trap failures, and nullable `mean_epistemic_queries_per_solved` (`null` when `0` solved). All numeric operations SHALL avoid float `.min()`/`.max()`, validate finiteness, and guard every zero divisor. Output artifacts SHALL explicitly record `phenomenal_consciousness_claim: false` and frame the benchmark strictly as an engineering agency evaluation.

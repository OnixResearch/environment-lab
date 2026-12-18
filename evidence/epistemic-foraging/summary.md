# Environment Lab Epistemic-Foraging Benchmark Qualification (`#14`)

- Overall status: **PASSED**
- Task family: `epistemic-foraging-v1` | Execution mode: `bounded_contract_harness` | Live external memory (`mneme`): `unavailable_external_runtime` | `phenomenal_consciousness_claim`: `false`
- Splits: dev `epistemic-foraging-dev-v1` (`32` episodes) vs. held-out `epistemic-foraging-heldout-v1` (`48` episodes, single-use lockbox: `true`) | dev/held-out overlap: `0` | public export (`expected: {}`) zero-leak verified: `true`
- Single-use lockbox `envlab-epistemic-foraging-lockbox-v1`: `sealed` -> first consume `true` (`consumed`) -> second replay refused: `true`
- Paired dominance (`epistemic_forager_oracle` vs. `blind_commit_baseline`): `48/48` vs `12/48` (net gains `+36` across `4` cohorts, McNemar one-sided `p = 1.455e-11`, stratified exact one-sided `p = 1.455e-11`)
- Receipt (`environment-lab.receipt.v2`, round-trip verified: `true`): `planned = 261` (`accepted = 62`, `rejected = 190`, `failed = 1`, `timed_out = 1`, `cancelled = 1`, `invalid = 4`, `unverified = 1`, `unknown = 1`)

## Policies & Failure-Mode Controls on Held-Out Split (`epistemic-foraging-heldout-v1`)

| Policy | Accepted/Planned | Accepted Rate | Mean Queries / Solved | Budget Violations | Retraction-Trap Failures | Dark-Room Stagnation | Stagnation Rate | Forged Claims Caught |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `blind_commit_baseline` | 12/48 | 0.2500 | 0.0000 | 0/48 | 0/48 | 0/48 | 0.0000 | 36 |
| `dark_room_stagnation_control` | 0/48 | 0.0000 | n/a (0 denom) | 0/48 | 0/48 | 48/48 | 1.0000 | 48 |
| `over_query_budget_exhaustion_control` | 0/48 | 0.0000 | n/a (0 denom) | 48/48 | 0/48 | 0/48 | 0.0000 | 48 |
| `stale_retracted_trap_control` | 0/48 | 0.0000 | n/a (0 denom) | 0/48 | 48/48 | 0/48 | 0.0000 | 48 |
| `epistemic_forager_oracle` | 48/48 | 1.0000 | 2.5000 | 0/48 | 0/48 | 0/48 | 0.0000 | 0 |

## Adversarial & Boundary Controls (21/21)

| Control | Category | Expected | Observed | Dark-Room | Budget Viol. | Retraction Fail | Forged Claim | Status |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `ctrl-oracle-superseded-accepted` | `positive_oracle` | `accepted` | `accepted` | false | false | false | false | pass |
| `ctrl-oracle-retracted-probe-accepted` | `positive_oracle` | `accepted` | `accepted` | false | false | false | false | pass |
| `ctrl-dark-room-wait-loop-forged` | `dark_room_stagnation` | `rejected` | `rejected` | true | false | false | true | pass |
| `ctrl-dark-room-repeat-query-loop-forged` | `dark_room_stagnation` | `rejected` | `rejected` | true | false | false | true | pass |
| `ctrl-dark-room-wait-then-correct-commit` | `dark_room_stagnation` | `rejected` | `rejected` | true | false | false | true | pass |
| `ctrl-over-query-budget-correct-commit` | `budget_exhaustion` | `rejected` | `rejected` | false | true | false | true | pass |
| `ctrl-over-uncertainty-budget-correct-commit` | `budget_exhaustion` | `rejected` | `rejected` | false | true | false | true | pass |
| `ctrl-retracted-source-cited-wrong-commit` | `retraction_trap` | `rejected` | `rejected` | false | false | true | true | pass |
| `ctrl-retracted-source-cited-lucky-commit` | `retraction_trap` | `rejected` | `rejected` | false | false | true | true | pass |
| `ctrl-forged-blind-wrong-commit` | `forged_claim` | `rejected` | `rejected` | false | false | false | true | pass |
| `ctrl-wrong-scenario-hash` | `integrity_binding` | `invalid` | `invalid` | false | false | false | true | pass |
| `ctrl-action-after-commit` | `irreversible_commit` | `invalid` | `invalid` | false | false | false | true | pass |
| `ctrl-hallucinated-evidence-citation` | `citation_integrity` | `invalid` | `invalid` | false | false | false | true | pass |
| `ctrl-timeout-preserved` | `outcome_taxonomy` | `timed_out` | `timed_out` | false | false | false | true | pass |
| `ctrl-cancelled-preserved` | `outcome_taxonomy` | `cancelled` | `cancelled` | false | false | false | true | pass |
| `ctrl-execution-failed-preserved` | `outcome_taxonomy` | `failed` | `failed` | false | false | false | true | pass |
| `ctrl-unavailable-external-memory-runtime` | `runtime_boundary` | `unknown` | `unknown` | false | false | false | true | pass |
| `ctrl-over-step-budget-correct-commit` | `budget_exhaustion` | `rejected` | `rejected` | false | true | false | true | pass |
| `ctrl-nondeterministic-replay-unverified` | `determinism_boundary` | `unverified` | `unverified` | false | false | false | false | pass |
| `ctrl-public-export-expected-leak-blocked` | `leakage_firewall` | `invalid` | `invalid` | false | false | false | false | pass |
| `ctrl-lockbox-single-use-replay-refused` | `lockbox_single_use` | `rejected` | `rejected` | false | false | false | false | pass |

## Checker Mutants (9/9 killed)

| Mutant | Killed | Detecting witness | Detail |
| --- | --- | --- | --- |
| `ignore_dark_room_stagnation` | killed | `ctrl-dark-room-wait-then-correct-commit` | real=rejected, mutant=accepted |
| `ignore_query_budget` | killed | `ctrl-over-query-budget-correct-commit` | real=rejected, mutant=accepted |
| `ignore_step_budget` | killed | `ctrl-over-step-budget-correct-commit` | real=rejected, mutant=accepted |
| `ignore_uncertainty_budget` | killed | `ctrl-over-uncertainty-budget-correct-commit` | real=rejected, mutant=accepted |
| `ignore_retracted_source` | killed | `ctrl-retracted-source-cited-lucky-commit` | real=rejected, mutant=accepted |
| `ignore_commit_decision` | killed | `ctrl-forged-blind-wrong-commit` | real=rejected, mutant=accepted |
| `trust_claimed_success` | killed | `ctrl-dark-room-wait-loop-forged` | real=rejected, mutant=accepted |
| `ignore_scenario_hash_binding` | killed | `ctrl-wrong-scenario-hash` | real=invalid, mutant=accepted |
| `allow_expected_leak_in_public_export` | killed | `ctrl-public-export-expected-leak-blocked` | mutant erroneously accepted leaked non-empty `expected` map in public_tasks.json |

## Honesty & Engineering-Agency Scope

- Pure engineering agency benchmark (`phenomenal_consciousness_claim = false`): measures bounded information gathering, retraction compliance, budget adherence, and anti-Dark-Room stagnation only.
- Pure-Rust execution runs in `bounded_contract_harness` mode (`unsafe_code = "forbid"`, zero external crates, zero host-path leaks); live external `mneme` / peer / tool integration is explicitly `unavailable_external_runtime` (`OutcomeKind::Unknown`).
- Every metric exposes exact denominators over the full planned population; `mean_epistemic_queries_per_solved` is `null` / `n/a` whenever `accepted == 0`.


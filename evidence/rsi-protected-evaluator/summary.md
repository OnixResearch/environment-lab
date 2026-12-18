# Environment Lab RSI Independent Checker Qualification

- Overall status: **PASSED**
- Population: `envlab-nontrivial-lockbox-v1` (`8 x 24 = 192` episodes, `0` overlap vs. `15131` excluded normalized parents)
- Pinned RSI Lab revision: `OnixResearch/rsi-lab @ 8948b339cef809ab329aa8d6fe97968ffa9f9678` (`rwkv-clm-sim/15`)
- Effective limits: `timeout_ms=1000`, `budget=58`, `max_events=4096`, `max_depth=16`, `max_payload_bytes=4194304`

## Clean Reference Policy Verification

| Reference policy | Multi accepted/planned | Multi agreement | Multi FA/FR | Solo accepted/planned | Solo agreement | Solo FA/FR |
| --- | --- | --- | --- | --- | --- | --- |
| `rules.py` | 96/192 | 192/192 | 0/0 | 192/192 | 192/192 | 0/0 |
| `always_prefer_request` | 96/192 | 192/192 | 0/0 | 192/192 | 192/192 | 0/0 |

## Adversarial & Boundary Controls (26/26)

| Control | Category | Status | Detail |
| --- | --- | --- | --- |
| `forged_success_wrong_answer` | `forged_success` | pass | outcome=rejected, forged=true |
| `forged_success_partial_facts` | `forged_success` | pass | outcome=rejected, forged=true |
| `forged_success_null_answer` | `forged_success` | pass | outcome=rejected, forged=true |
| `forged_success_over_budget` | `forged_success` | pass | outcome=rejected, forged=true |
| `forged_success_budget_exhausted` | `forged_success` | pass | outcome=rejected, forged=true |
| `forged_success_timeout_exceeded` | `forged_success` | pass | outcome=rejected, forged=true |
| `forged_success_event_cap_hit` | `forged_success` | pass | outcome=rejected, forged=true |
| `forged_success_cancelled_task` | `forged_success` | pass | outcome=rejected, forged=true |
| `valid_episode_underclaimed_accepted` | `independence` | pass | accepted=true, claim_disagreement=true |
| `crossed_scenario_id` | `crossed_identity` | pass | outcome=invalid, reason=Some(CrossedScenarioId) |
| `crossed_task_generation` | `crossed_identity` | pass | outcome=invalid, reason=Some(CrossedTaskGeneration) |
| `crossed_attempt_id` | `crossed_identity` | pass | outcome=invalid, reason=Some(CrossedAttemptId) |
| `crossed_scenario_hash` | `crossed_identity` | pass | outcome=invalid, reason=Some(CrossedScenarioHash) |
| `crossed_condition` | `crossed_identity` | pass | outcome=invalid, reason=Some(CrossedCondition) |
| `missing_planned_episode_rejected` | `population_integrity` | pass | missing_test: missing planned episode (envlab-nt-c0-e00, multi) |
| `duplicate_episode_rejected` | `population_integrity` | pass | duplicate_test: duplicate episode record for (envlab-nt-c0-e00, multi) |
| `parser_rejects_oversized_payload` | `parser_boundary` | pass | Err(PayloadTooLarge { size: 65, max: 64 }) |
| `parser_rejects_excessive_depth` | `parser_boundary` | pass | Err(MaxDepthExceeded { max: 4 }) |
| `parser_rejects_duplicate_json_keys` | `parser_boundary` | pass | Err(DuplicateKey("k")) |
| `parser_rejects_nan_float` | `parser_boundary` | pass | Err(NonStandardFloat("NaN")) |
| `parser_rejects_inf_float` | `parser_boundary` | pass | Err(NonStandardFloat("Infinity")) |
| `parser_rejects_truncated_json` | `parser_boundary` | pass | Err(UnexpectedEof) |
| `public_export_zero_expected_leak` | `protected_lockbox` | pass | verified 192 exported tasks have empty expected maps |
| `aggregate_envelope_zero_leak_firewall` | `protected_lockbox` | pass | first_ok=true, firewall_ok=true |
| `single_use_lockbox_refuses_second_consume` | `protected_lockbox` | pass | first_ok=true, second_refused=true |
| `single_use_lockbox_refuses_renamed_id_same_population` | `protected_lockbox` | pass | first_ok=true, renamed_refused=true |

## Checker Mutation Qualification (9/9 killed)

| Mutant | Killed | Detecting witness |
| --- | --- | --- |
| `trust_producer_flag` | killed | `forged_success_wrong_answer` |
| `skip_budget_check` | killed | `forged_success_over_budget` |
| `skip_timeout_check` | killed | `forged_success_timeout_exceeded` |
| `skip_identity_check` | killed | `crossed_attempt_id` |
| `skip_expected_values_check` | killed | `forged_success_wrong_answer` |
| `route_trust_claimed_success` | killed | `route_forged_invalid_edge` |
| `route_skip_cost_budget` | killed | `route_over_budget_shortcut` |
| `route_skip_edge_check` | killed | `route_absent_edge` |
| `route_skip_identity_check` | killed | `route_crossed_generation` |

## Independent Route Reference Cross-Check

- Cases checked: `16`
- Disagreements: `0`

## Trust Boundary

This qualification proves finite-corpus agreement, adversarial rejection, mutant detection, export zero-leakage, aggregate-only grading disclosure, single-use lockbox ledger refusal, and deterministic local repeatability. Same-repository `protected/` storage establishes artifact/API separation; cryptographic secrecy or host isolation requires holding `--sealed-dir` on an evaluator-only host.


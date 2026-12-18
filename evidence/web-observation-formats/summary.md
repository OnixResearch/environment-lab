# Environment Lab Web-Page Observation Format Comparison (`#11`)

- Overall status: **PASSED**
- Corpus: `web-observation-corpus-v1` (`6` frozen localhost pages) | Tokenizer: `envlab-wordpunct-v1` (differs from 4-char estimate: `true`)
- Pinned upstream reference: `nhrbuilds/flashbrowse @ c5f1d4d2e1adf33d10ace647e76e3aba85d4e113` (`Apache-2.0`, created `2026-11-07`, `copied_compressor_code = false`, `author_claims_gating = false`)
- Execution mode: `bounded_contract_harness` | Live browser/flashbrowse capture: `unavailable_external_runtime` | Model execution: `model_free_non_goal` | Adoption: `no_product_adoption_observation_checker_only`
- Receipt (`environment-lab.receipt.v2`, round-trip verified: `true`): `planned = 36` (`accepted = 12`, `rejected = 16`, `failed = 2`, `timed_out = 1`, `cancelled = 1`, `invalid = 2`, `unverified = 1`, `unknown = 1`)

## Format Comparison Across Frozen Localhost Corpus (Deterministic Contract Fixture)

| Format | Accepted/Planned | Total Bytes | Tokens (`envlab-wordpunct-v1`) | Required Facts | Addressable Actionables | False Inclusions | 2-Run Byte-Identical |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `raw_html` | 0/6 | 3787 | 1713 | 33/34 | 0/21 | 7/8 | true |
| `cdp_full_axtree` | 6/6 | 20271 | 10088 | 34/34 | 21/21 | 0/8 | true |
| `flashbrowse_axtree` | 6/6 | 1629 | 624 | 34/34 | 21/21 | 0/8 | true |

## Per-Page Checked Outcomes

| Page | Format | Bytes | Tokens | Facts | Actionables | False Inclusions | 2-Run Identical | Outcome |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `page-long-table-v1` | `raw_html` | 1123 | 632 | 24/24 | 0/6 | 1/1 | true | `rejected_content_and_false_inclusion` |
| `page-long-table-v1` | `cdp_full_axtree` | 11663 | 5987 | 24/24 | 6/6 | 0/1 | true | `accepted` |
| `page-long-table-v1` | `flashbrowse_axtree` | 542 | 236 | 24/24 | 6/6 | 0/1 | true | `accepted` |
| `page-mixed-form-v1` | `raw_html` | 680 | 263 | 2/2 | 0/5 | 1/1 | true | `rejected_content_and_false_inclusion` |
| `page-mixed-form-v1` | `cdp_full_axtree` | 2026 | 972 | 2/2 | 5/5 | 0/1 | true | `accepted` |
| `page-mixed-form-v1` | `flashbrowse_axtree` | 269 | 97 | 2/2 | 5/5 | 0/1 | true | `accepted` |
| `page-nested-nav-v1` | `raw_html` | 544 | 260 | 2/2 | 0/3 | 1/1 | true | `rejected_content_and_false_inclusion` |
| `page-nested-nav-v1` | `cdp_full_axtree` | 1694 | 813 | 2/2 | 3/3 | 0/1 | true | `accepted` |
| `page-nested-nav-v1` | `flashbrowse_axtree` | 198 | 74 | 2/2 | 3/3 | 0/1 | true | `accepted` |
| `page-modal-dialog-v1` | `raw_html` | 596 | 228 | 2/2 | 0/3 | 1/1 | true | `rejected_content_and_false_inclusion` |
| `page-modal-dialog-v1` | `cdp_full_axtree` | 1763 | 832 | 2/2 | 3/3 | 0/1 | true | `accepted` |
| `page-modal-dialog-v1` | `flashbrowse_axtree` | 239 | 83 | 2/2 | 3/3 | 0/1 | true | `accepted` |
| `page-offscreen-aria-hidden-v1` | `raw_html` | 539 | 207 | 2/2 | 0/2 | 3/3 | true | `rejected_content_and_false_inclusion` |
| `page-offscreen-aria-hidden-v1` | `cdp_full_axtree` | 1540 | 739 | 2/2 | 2/2 | 0/3 | true | `accepted` |
| `page-offscreen-aria-hidden-v1` | `flashbrowse_axtree` | 166 | 62 | 2/2 | 2/2 | 0/3 | true | `accepted` |
| `page-embedded-iframe-v1` | `raw_html` | 305 | 123 | 1/2 | 0/2 | 0/1 | true | `rejected_content_incomplete` |
| `page-embedded-iframe-v1` | `cdp_full_axtree` | 1585 | 745 | 2/2 | 2/2 | 0/1 | true | `accepted` |
| `page-embedded-iframe-v1` | `flashbrowse_axtree` | 215 | 72 | 2/2 | 2/2 | 0/1 | true | `accepted` |

## Adversarial & Boundary Controls (18/18)

| Control | Category | Format | Expected | Observed | Forged Claim | Status |
| --- | --- | --- | --- | --- | --- | --- |
| `dropped_table_cell_rejected` | `content_recall_control` | `flashbrowse_axtree` | `rejected_content_incomplete` | `rejected_content_incomplete` | true | pass |
| `truncated_long_row_rejected` | `content_recall_control` | `flashbrowse_axtree` | `rejected_content_incomplete` | `rejected_content_incomplete` | true | pass |
| `raw_html_forbidden_hidden_content_rejected` | `false_inclusion_control` | `raw_html` | `rejected_content_and_false_inclusion` | `rejected_content_and_false_inclusion` | true | pass |
| `aria_hidden_leaked_into_axtree_rejected` | `false_inclusion_control` | `flashbrowse_axtree` | `rejected_false_inclusion` | `rejected_false_inclusion` | true | pass |
| `inert_modal_background_leaked_rejected` | `false_inclusion_control` | `flashbrowse_axtree` | `rejected_false_inclusion` | `rejected_false_inclusion` | true | pass |
| `unaddressable_action_missing_id_rejected` | `addressability_control` | `flashbrowse_axtree` | `rejected_content_incomplete` | `rejected_content_incomplete` | true | pass |
| `duplicate_emitted_action_id_rejected` | `addressability_control` | `flashbrowse_axtree` | `rejected_content_incomplete` | `rejected_content_incomplete` | true | pass |
| `wrong_role_for_emitted_id_rejected` | `addressability_control` | `flashbrowse_axtree` | `rejected_content_incomplete` | `rejected_content_incomplete` | true | pass |
| `iframe_content_missing_in_outer_only_capture_rejected` | `iframe_boundary_control` | `flashbrowse_axtree` | `rejected_content_incomplete` | `rejected_content_incomplete` | true | pass |
| `ignored_cdp_node_cannot_satisfy_required_fact` | `cdp_semantics_control` | `cdp_full_axtree` | `rejected_content_incomplete` | `rejected_content_incomplete` | true | pass |
| `nondeterministic_two_run_capture_unverified` | `repeatability_control` | `flashbrowse_axtree` | `nondeterministic_capture` | `nondeterministic_capture` | true | pass |
| `capture_build_failed_is_complete_row` | `failure_accounting_control` | `flashbrowse_axtree` | `capture_build_failed` | `capture_build_failed` | false | pass |
| `capture_launch_failed_is_complete_row` | `failure_accounting_control` | `cdp_full_axtree` | `capture_launch_failed` | `capture_launch_failed` | false | pass |
| `capture_timed_out_preserved` | `failure_accounting_control` | `flashbrowse_axtree` | `timed_out` | `timed_out` | false | pass |
| `capture_cancelled_preserved` | `failure_accounting_control` | `raw_html` | `cancelled` | `cancelled` | false | pass |
| `unavailable_live_browser_runtime_unknown` | `runtime_boundary_control` | `flashbrowse_axtree` | `unavailable_external_runtime` | `unavailable_external_runtime` | false | pass |
| `tampered_manifest_digest_invalid` | `integrity_control` | `flashbrowse_axtree` | `invalid` | `invalid` | true | pass |
| `malformed_cdp_json_invalid` | `integrity_control` | `cdp_full_axtree` | `invalid` | `invalid` | true | pass |

## Checker Mutants (9/9 killed)

| Mutant | Killed | Detecting witness |
| --- | --- | --- |
| `trust_producer_claimed_complete` | killed | `dropped_table_cell_rejected` |
| `ignore_forbidden_content` | killed | `raw_html_forbidden_hidden_content_rejected` |
| `ignore_actionable_id_addressability` | killed | `raw_html_forbidden_hidden_content_rejected` |
| `skip_two_run_byte_identity_check` | killed | `nondeterministic_two_run_capture_unverified` |
| `collapse_unavailable_runtime_to_accepted` | killed | `unavailable_live_browser_runtime_unknown` |
| `ignore_manifest_digest_binding` | killed | `tampered_manifest_digest_invalid` |
| `credit_ignored_cdp_ax_nodes` | killed | `ignored_cdp_node_cannot_satisfy_required_fact` |
| `skip_all_but_first_required_fact` | killed | `dropped_table_cell_rejected` |
| `allow_duplicate_action_ids` | killed | `duplicate_emitted_action_id_rejected` |

## Honesty & Non-Goal Boundaries

- Pure-Rust execution runs in `bounded_contract_harness` mode (`unsafe_code = "forbid"`, zero copied flashbrowse code, zero live public browsing, zero stealth/MCP/network-interception tests, zero model execution).
- Live pinned Chrome + `flashbrowse dump --resource-policy agent-default` localhost capture is explicitly `unavailable_external_runtime` and is NEVER substituted by deterministic contract fixtures.
- Upstream X and README token figures remain non-gating `unverified_author_claims` and are not reproduction targets.


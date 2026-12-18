# Environment Lab Source-Bound Chronological Observation Comparison (`#8`)

- Overall status: **PASSED**
- Corpus: `chronological-native-repair-corpus-v1` (grounded in `#6` frozen native repair tasks) | Execution mode: `bounded_contract_harness`
- Live repeated model trials: `unavailable_external_runtime` | Voice-interface usability: `unavailable_external_runtime`
- Scoped adoption decision (Animus/Kiln/Rats): **`defer_adoption_pending_live_model_trials`** | Receipt round-trip: `true`

## Three-Arm Deterministic Contract Comparison

| Arm | Planned | Accepted | Rejected | Missing | Timed out | Cancelled | Invalid | Total tokens | Unsuccessful tokens | Truncated |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `narration_only` | 6 | 3 | 2 | 1 | 0 | 0 | 0 | 68 | 32 | 0 |
| `narration_plus_chronological_context` | 6 | 6 | 0 | 0 | 0 | 0 | 0 | 133 | 0 | 0 |
| `valid_reordered_context_control` | 6 | 5 | 1 | 0 | 0 | 0 | 0 | 133 | 27 | 0 |

## Chronological & Source-Binding Validator Controls (14/14)

| Control | Category | Expected | Observed | Status |
| --- | --- | --- | --- | --- |
| `future_event_beyond_cutoff_seq` | `future_leakage` | `future_leakage_rejected` | `future_leakage_rejected` | pass |
| `future_timestamp_beyond_cutoff_ms` | `future_leakage` | `future_leakage_rejected` | `future_leakage_rejected` | pass |
| `source_substitution_stale_blob_retarget_attempt` | `source_binding` | `mismatched_source_binding_rejected` | `mismatched_source_binding_rejected` | pass |
| `interleaved_edit_stale_snapshot_comment` | `source_binding` | `mismatched_source_binding_rejected` | `mismatched_source_binding_rejected` | pass |
| `invalid_duplicate_sequence` | `sequence_integrity` | `invalid_sequence_rejected` | `invalid_sequence_rejected` | pass |
| `invalid_regressing_timestamp` | `sequence_integrity` | `invalid_sequence_rejected` | `invalid_sequence_rejected` | pass |
| `missing_event_sequence_gap` | `sequence_integrity` | `invalid_sequence_rejected` | `invalid_sequence_rejected` | pass |
| `utf16_surrogate_split_rejected` | `utf16_coordinates` | `invalid_utf16_range_rejected` | `invalid_utf16_range_rejected` | pass |
| `valid_utf16_non_ascii_selection` | `utf16_coordinates` | `valid` | `valid` | pass |
| `truncation_reported_accurately` | `budget_truncation` | `truncated=true,delivered=[1],dropped=[2]` | `truncated=true,delivered=[1],dropped=[2]` | pass |
| `untrusted_browser_clipboard_instruction_isolation` | `untrusted_data_isolation` | `isolated_patterns=1` | `isolated_patterns=1` | pass |
| `failed_delivery_retains_draft` | `draft_retention` | `retained_draft_seqs=[2]` | `retained_draft_seqs=[2]` | pass |
| `fluent_explanation_forged_success_rejected` | `independent_checker` | `rejected,forged_claim_detected=true` | `rejected,forged_claim_detected=true` | pass |
| `valid_reordered_context_control_measured` | `context_order_control` | `valid,order_mode=valid_reordered_control` | `valid,order_mode=valid_reordered_control` | pass |

## Provenance & Scope Notes

- Independently authored fixtures inspired by `oxidecomputer/attend @ 650cbc04` (MIT) and `oxidecomputer/skepsis @ c86cd1f7` (MPL-2.0 in `LICENSE2`); zero upstream source code copied, zero live hooks/clipboard/audio capture.
- Browser/clipboard/source text is isolated as `untrusted_data_only`; future events beyond cutoff, stale blobs, interleaved snapshot mismatches, and invalid UTF-16 ranges are rejected rather than silently retargeted.
- Deterministic contract replay does NOT establish live LLM benefit or voice usability; adoption remains deferred until live trials measure benefit.


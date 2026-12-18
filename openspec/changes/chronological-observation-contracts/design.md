# Design: Source-Bound Chronological Observation Contracts (`#8`)

## Pure-Rust Core (`src/chronological.rs`)

Zero external dependencies, `unsafe_code = "forbid"`, deterministic with zero I/O or clocks:

1. **Finite Source-Bound Event Schema**:
   - `SourceBinding`: `repo`, `base_revision`, `diff_snapshot_sha256`, `file_path`, `blob_sha256`, `side` (`Base` | `Head`), `range_start_utf16`, `range_end_utf16`, `encoding` (`"utf-16"`).
   - `ObservationEvent`: `seq: u64`, `timestamp_ms: u64`, `kind` (`Narration`, `EditorSelection`, `BrowserSelection`, `ShellContext`, `FileEdit`, `ReviewComment`, `DeliveryAttempt`), `source_binding: Option<SourceBinding>`, `redaction_disposition` (`Unredacted`, `RedactedSensitive`, `Withheld`), `observation_source` (`AuthoredTextFixture`, `AsrTranscript`, `EditorSurface`, `BrowserSurface`, `ShellSurface`), `trust_class` (`UntrustedDataOnly`), `delivery_state` (`Delivered`, `FailedDraftRetained`), `content`, `token_count`.
   - `ObservationBounds`: `max_events`, `max_tokens`, `max_bytes`, `decision_cutoff_seq`, `decision_cutoff_ms`.

2. **Strict Chronological & Source-Revision Validator (`validate_observation_stream`)**:
   - Validates every event against the frozen `SnapshotRegistry` (pinned `repo`, `base_revision`, `diff_snapshot_sha256`, `file_path -> (blob_sha256, content)`):
     - **Future leakage rejection**: `event.seq > bounds.decision_cutoff_seq` or `event.timestamp_ms > bounds.decision_cutoff_ms` -> `FutureLeakageRejected`.
     - **Sequence & clock monotonicity**: in strict chronological mode, `seq` must start at `1` and increment contiguously (`prev + 1`) with monotonic `timestamp_ms`; gaps, duplicates, or clock regressions -> `InvalidSequenceRejected`. In `valid_reordered_context_control` mode, validates that the event set is an exact permutation of the validated chronological set (no missing, duplicate, or future events) while recording `order_mode = "valid_reordered_control"`.
     - **Exact source-revision binding**: validates `repo`, `base_revision`, `diff_snapshot_sha256`, `file_path`, and `blob_sha256` against the pinned snapshot; mismatched blob/snapshot (stale blob or interleaved edit retarget attempt) -> `MismatchedSourceBindingRejected` (never silently retargeted to a newer file!).
     - **UTF-16 range validation**: computes exact UTF-16 code units of the bound file blob, rejects `start > end`, `end > utf16_len`, or offsets landing inside a UTF-16 surrogate pair (`InvalidUtf16RangeRejected`).
     - **Untrusted-data isolation**: enforces `trust_class == UntrustedDataOnly` and detects command-dispatch / instruction-injection text inside browser/clipboard/source observations while keeping it non-executable data.
     - **Explicit truncation & delivery manifest**: applies `max_events`, `max_tokens`, `max_bytes`, returning `truncated: bool`, `delivered_event_seqs`, `dropped_event_seqs`, `tokens_delivered`, `bytes_delivered`, and `retained_drafts` for `FailedDraftRetained` events.

3. **Three-Arm Comparison Over Frozen Source-Bound Repair Corpus (`compare_chronological_observations`)**:
   - Six frozen recorded scenarios grounded in `#6`'s native repair tasks (`chrono-disambiguated-build-v1`, `chrono-ambiguous-pronoun-clamp-v1`, `chrono-interleaved-edit-oob-v1`, `chrono-utf16-selection-replay-v1`, `chrono-asr-noise-factor-v1`, `chrono-failed-delivery-draft-v1`).
   - Compares 3 arms under identical tasks, identical independent repair-patch checker (never trusting fluent explanation or `claimed_success`), and identical observation/token/cost bounds:
     1. `narration_only`
     2. `narration_plus_chronological_context`
     3. `valid_reordered_context_control` (measured cleanly without requiring deterioration or model self-detection)
   - Retains every `(task, arm)` outcome (`accepted`, `rejected`, `missing`, `timed_out`, `cancelled`, `invalid`), unsuccessful work, total token/budget cost, truncation flags, and exact delivered-information inventory.
   - Runs 14 explicit adversarial & validator controls covering future leakage, stale blob/source substitution, interleaved edit retargeting, duplicate/regressing/gapped sequences, UTF-16 surrogate split & valid non-ASCII BMP+supplementary selections, truncation reporting, untrusted browser/clipboard isolation, ASR noise factor separation, failed-delivery draft retention, forged fluent explanation rejection, and valid reordered control acceptance.
   - Emits lossless `environment-lab.receipt.v2` receipts verified via round-trip serialization, with explicit `adoption_decision = "defer_adoption_pending_live_model_trials"`.

## Imperative CLI Shell (`src/main.rs`)

Adds:
```sh
environment-lab compare-chronological-observations --out NEW_DIRECTORY
```
Publishes byte-identical `comparison.json`, `receipt.json`, `summary.md`, and empty `COMPLETE` marker last into a fresh directory.

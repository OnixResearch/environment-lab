# Source-Bound Chronological Observation Requirements (`#8`)

## Requirement: strict chronological visibility and source-revision binding

The observation validator SHALL reject any event beyond the declared chronological decision cutoff (`seq > decision_cutoff_seq` or `timestamp_ms > decision_cutoff_ms`), any duplicate/regressing/gapped sequence in chronological mode, any stale/mismatched `base_revision`, `diff_snapshot_sha256`, or `blob_sha256` (never silently retargeting comments or selections to a modified file), and any out-of-bounds or surrogate-splitting UTF-16 range.

## Requirement: untrusted-data isolation, truncation, and draft retention

Browser, clipboard, shell, and source-text observations SHALL be preserved strictly as `untrusted_data_only` (never executable instructions or permission). Budget truncation SHALL report exact delivered and dropped event manifests per arm. Failed delivery events SHALL retain their drafts without silent loss or fabricated delivery.

## Requirement: three-arm bounded comparison with independent checking

Environment Lab SHALL compare `narration_only`, `narration_plus_chronological_context`, and `valid_reordered_context_control` across the same frozen source-bound coding tasks and independent checker, retaining accepted, rejected, missing, timed-out, cancelled, and invalid outcomes plus total cost and unsuccessful work. Valid reordered context SHALL be measured without requiring deterioration or model self-detection. A fluent explanation or agent success flag SHALL NOT count as acceptance.

## Requirement: honest separation of replay vs. live trials and scoped adoption decision

Deterministic replay of authored text fixtures SHALL remain explicitly distinct from repeated live model trials (`unavailable_external_runtime`), ASR transcription noise (reported as a separate factor), and voice-interface usability. Adoption for Animus/Kiln/Rats SHALL remain deferred until live trials establish measured benefit.

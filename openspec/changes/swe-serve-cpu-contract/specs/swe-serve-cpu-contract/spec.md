# Bounded SWE-Serve CPU Task & Checker Requirements (`#7`)

## Requirement: pinned ss-sgl24932 contract, separate licenses, and bounded limits

Environment Lab SHALL pin `NVIDIA/swe-serve @ 84d8fd92739a4a76ceddba56e5a70605921c4ad2` task `ss-sgl24932` with exact revision/file/test/image/Harbor metadata, separate Apache-2.0 harness licensing from task/dependency/model/image terms, explicit observation/edit/execution surfaces, frozen CPU/RAM/disk/timeout/network/output/attempt bounds, and non-gating labels for all unverified upstream claims.

## Requirement: independent per-test checking with non-collapsing failure taxonomy

The independent checker SHALL evaluate actual authoritative test outcomes and an independently specified minimal witness rather than trusting reward scalars, harness exit codes, or stdout success text.

### Scenario: unavailable container runtime and setup failure never count as no-op rejection

When the external container runtime is unavailable (`unavailable_external_runtime`) or environment setup fails (`setup_or_tool_failure`), the checker SHALL NOT classify an unchanged/no-op candidate as `semantic_rejection` or `valid_acceptance`.

### Scenario: adversarial controls, identity invalidation, replay, and mutant killing

Qualification SHALL pass positive and negative controls including plausible incorrect patch, forged-success patch, missing required test, altered checker bytes, stale candidate/base/image/harness/test identities, truncated output, timeout, cancellation, and run-mode (`closed_book`/`open_book`) preservation. Fresh checker replay SHALL reproduce retained verdicts without trusting historical reward scalars and invalidate incompatible identity changes. All `8/8` planted checker mutants SHALL be killed.

# Design: Bounded SWE-Serve CPU Task & Independent Checker Contract (`#7`)

## Pure-Rust Core (`src/swe_serve.rs`)

Zero external dependencies, `unsafe_code = "forbid"`, pure deterministic evaluation:

1. **Pinned SWE-Serve CPU Task Contract (`pinned_ss_sgl24932_contract`)**:
   - Pinned to `NVIDIA/swe-serve @ 84d8fd92739a4a76ceddba56e5a70605921c4ad2`, task `ss-sgl24932` (initial 1-task CPU profile; max expansion cap `3` CPU tasks only after live disposable positive/negative controls pass).
   - Separate provenance pins: SWE-Serve commit, task files & content digests, SGLang base revision, instructions digest, reference patch digest, authoritative test suite digest, authoritative checker script digest, container image pin, Harbor/runtime version pin.
   - Separate license metadata: `harness_license = "Apache-2.0"` recorded distinctly from `task_source_license`, `dependency_licenses`, `model_terms`, and `container_image_terms`.
   - Explicit visibility/edit/execution surface: visible observations, allowed edits, allowed commands, hidden authoritative expectations, and candidate artifact definition (unified patch + SHA-256).
   - Frozen resource & execution limits (versioned): `cpu_cores = 4`, `memory_gib = 16`, `disk_gib = 40`, `step_timeout_ms = 60_000`, `command_timeout_ms = 120_000`, `overall_timeout_ms = 600_000`, `max_attempts = 3`, `max_output_bytes = 262_144`, `network_policy = "closed_book_proxy_audited"`, `process_limits_prove_sandbox_isolation = false`.
   - Non-gating upstream claims list explicitly marked `unverified_upstream_claim`.

2. **Independent Outcome Checker (`check_swe_serve_candidate`)**:
   - Evaluates `SweServeCandidateArtifact` (actual per-test outcomes `Vec<SweServeTestOutcome>`, candidate patch SHA-256, pinned identity fields, `effective_run_mode`, `proxy_audit_log_sha256`, `container_runtime_available`, `setup_failed`, `timed_out`, `cancelled`, `truncated`, `observed_checker_sha256`, untrusted `claimed_reward`, and untrusted `stdout_excerpt`).
   - Strict precedence:
     1. Runtime unavailability (`!container_runtime_available` -> `UnsupportedOrUnavailable`, NEVER counting as no-op rejection!).
     2. Setup/tool failure (`setup_failed` -> `SetupOrToolFailure`, NEVER counting as no-op rejection!).
     3. Altered checker bytes (`observed_checker_sha256 != contract.checker_sha256` -> `CheckerFailure`).
     4. Identity mismatch across task ID, generation, SWE-Serve commit, SGLang base revision, container image digest, Harbor version, or tests digest -> `StaleOrAlteredIdentity` (invalidating incompatible reuse).
     5. Timeout (`TimedOut`) and cancellation (`Cancelled`).
     6. Truncated output or missing required authoritative test / minimal witness (`IncompleteEvidence`).
     7. Authoritative per-test outcome evaluation (never trusting `claimed_reward` or stdout `"PASS"`): all authoritative tests pass with matching output digests -> `ValidAcceptance`; otherwise -> `SemanticRejection` (setting `forged_claim = true` when candidate claimed reward `>= 1.0` or success).
   - Disjoint 9-state taxonomy (`ValidAcceptance`, `SemanticRejection`, `CheckerFailure`, `SetupOrToolFailure`, `UnsupportedOrUnavailable`, `TimedOut`, `Cancelled`, `IncompleteEvidence`, `StaleOrAlteredIdentity`) conserving exact denominators and mapping losslessly to `environment-lab.receipt.v2` `OutcomeCounts`.

3. **Qualification Controls, Fresh Replay & Mutants (`qualify_swe_serve_checker`)**:
   - Positive control (`reference_solution_valid`), no-op semantic rejection control (`noop_semantic_rejection`), no-op unavailable runtime control (`noop_unavailable_container_not_rejection`), no-op setup failure control (`noop_setup_failure_not_rejection`), plausible incorrect patch, forged-success stdout/reward patch, missing required test, altered checker bytes, stale candidate/base/image/harness/tests controls, truncated result, timeout, cancellation, and open-book vs closed-book mode preservation control.
   - Fresh independent checker replay over retained accepted & rejected candidates ignoring historical reward scalars, plus identity-mutation invalidation checks.
   - `8/8` planted checker mutants killed (`AcceptAll`, `RejectAll`, `TrustRewardScalar`, `CountSetupFailureAsNoopRejection`, `CountUnavailableAsNoopRejection`, `IgnoreAlteredCheckerBytes`, `IgnoreMissingRequiredTest`, `IgnoreStaleBaseRevision`).

## Imperative CLI Shell (`src/main.rs`)

Adds:
```sh
environment-lab qualify-swe-serve --out NEW_DIRECTORY
```
Publishes byte-identical `qualification.json`, `receipt.json`, `summary.md`, and empty `COMPLETE` marker last into a fresh directory.

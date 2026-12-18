# Bounded SWE-Serve CPU Task & Independent Checker Contract (`#7`)

## Why

GitHub issue `#7` asks Environment Lab to qualify one documented CPU inference-engineering task (`ss-sgl24932`) from `NVIDIA/swe-serve @ 84d8fd92739a4a76ceddba56e5a70605921c4ad2` as a reproducible Environment Lab task/checker contract profile before comparative agent runs (expanding to at most 3 CPU tasks only after live positive and negative controls pass; explicitly NOT all 53 tasks and NOT GPU H100 tasks).

Upstream SWE-Serve claims (53 SGLang engineering tasks = 12 CPU + 41 GPU; H100 80GB SXM5 / >=20 CPU cores / 128 GiB host RAM / 1 TB disk; oracle = 1, no-op = 0; `--closed-book` network proxy policy) are unverified upstream claims and non-gating until independently executed in a qualified disposable container environment. Neither CPU qualification nor the upstream H100 specification establishes a Spark/SM121 port, and Inference Lab's synthetic serving-trace replay cannot substitute for semantic task checking.

## Hypothesis and Comparison Structure

- **Hypothesis**: Defining an explicit pinned contract for `ss-sgl24932` (swe-serve commit, task files, SGLang base revision, instructions, reference patch, authoritative tests, container image, Harbor/runtime pin, separate Apache-2.0 harness vs. task/dependency/model/image license terms, finite CPU/RAM/disk/timeout/network/output/attempt bounds) and qualifying an independent pure-Rust checker over per-test outcomes (never bare reward scalars or harness exit codes) will:
  1. Accept the reference-solution witness (`ValidAcceptance`) and reject unchanged/no-op and plausible incorrect patches (`SemanticRejection`), including forged-success stdout/reward claims;
  2. Never count unavailable container infrastructure (`UnsupportedOrUnavailable`) or setup failure (`SetupOrToolFailure`) as rejection of the no-op candidate;
  3. Catch missing required tests, altered checker bytes (`CheckerFailure`), stale candidate/base/image/harness/test identities (`StaleOrAlteredIdentity`), incomplete/truncated reports (`IncompleteEvidence`), timeouts (`TimedOut`), and cancellations (`Cancelled`);
  4. Preserve effective run mode (`closed_book` vs `open_book`) and proxy audit log provenance without claiming uncontamination or sandbox isolation from process limits alone;
  5. Reproduce verdicts via fresh checker replay without trusting historical reward scalars, kill `100%` (`8/8`) of planted checker mutants, and emit lossless `environment-lab.receipt.v2` receipts with exact denominators.
- **Baseline**: Upstream SWE-Serve scalar reward (`0`/`1`) and harness exit status without independent per-test witness verification, altered-checker detection, or non-collapsing failure taxonomy.
- **Common inputs**: Pinned `ss-sgl24932` CPU task contract (`NVIDIA/swe-serve @ 84d8fd92739a4a76ceddba56e5a70605921c4ad2`), independently specified minimal witness, bounded resource/time limits, and adversarial qualification corpus.
- **Changed factor**: Addition of pure-Rust module `src/swe_serve.rs`, CLI subcommand `qualify-swe-serve --out NEW_DIRECTORY`, adversarial + mutation qualification suite, and fresh replay verification.

## Metric Meanings, Bounds, and Limitations

- **Execution mode boundary**: Pure-Rust qualification executes in `bounded_contract_harness` mode (`unsafe_code = "forbid"`, zero external dependencies). Live Docker/Compose + Harbor + SGLang container execution is NOT performed inside `environment-lab` and is explicitly reported as `unavailable_external_runtime` (`UnsupportedOrUnavailable`, mapped to `OutcomeKind::Unknown`) — never collapsed to `ValidAcceptance`, `SemanticRejection`, or `0`.
- **Non-gating upstream claims**: Upstream task counts, hardware requirements, oracle/no-op expectations, and `--closed-book` proxy descriptions are tagged `unverified_upstream_claim` and remain non-gating.
- **Cost & isolation honesty**: Preparation/build/check/cleanup cost slots are separated from later agent cost and remain `null` (`unknown`) for unexecuted container runs. Process limits alone explicitly do NOT prove sandbox isolation (`process_limits_prove_sandbox_isolation = false`).

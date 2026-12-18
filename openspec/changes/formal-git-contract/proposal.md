# Formal-Git Lean Model & Differential Git Checker Contract (`#9`)

## Why

GitHub issue `#9` tracks using the `formal-git` Lean 4 model and differential-testing corpus (bookmarked at `https://x.com/NatalieMarleny/status/2113611475554124091`, 2026-11-17) as a frozen task source with an independent checker qualified against known-bad Git implementations — with a hard upstream gate: **"Do not start [consuming the upstream corpus] until the corpus is public and security disclosure is done."**

The authors' claims (~30% of Git modeled in Lean 4, >100 potential defects, >10k pinned differential cases) are unverified author claims, not Environment Lab results. Moreover, per `AGENTS.md` and `docs/source-review.md`, Compiler Lab owns formal-backend qualification (reusing the `oracle_matrix.rs` principle of keeping formal/runtime verdicts separate and classifying claimed divergence without a distinguishing witness as `Inconclusive`), and Environment Lab must NEVER copy a proof runner or fabricate a Lean 4 binary.

## Hypothesis and Comparison Structure

- **Hypothesis**: Defining the pinned `formal-git` model reference contract, enforcing an explicit release/disclosure embargo gate for the upstream corpus, and qualifying a pure-Rust differential git-operation checker against 5 owned synthetic git-operation specs and known-bad implementations (strictly separating formal Lean certificate verdicts from runtime differential execution) will:
  1. Block any upstream `formal-git` corpus ingestion while `corpus_public == false` or `security_disclosure_complete == false` (`EmbargoedUpstreamCorpus`);
  2. Never collapse an absent Lean 4 binary (`UnavailableLeanBinary`) into `Certified`, `Accepted`, or `0`;
  3. Separate formal certificate verdicts from runtime differential verdicts, preserving `CertificateRuntimeDisagreement` and classifying any claimed runtime divergence lacking a distinguishing input/state witness as `InconclusiveNoWitness`;
  4. Catch `5/5` known-bad git implementations (`update-ref` CAS violation, object OID truncation, index conflict stage loss, merge-base ancestry violation, and `check-ref-format` path traversal) with explicit distinguishing witnesses even when candidates claim success, and kill `100%` (`8/8`) of planted checker mutants.
- **Baseline**: Unqualified proposal bookmark with no release-gate enforcement, no separated formal-vs-runtime verdict schema, and no known-bad differential checker controls.
- **Common inputs**: Pinned `formal-git` reference metadata (`unreleased_embargoed`), 5 owned public contract-qualification git-operation specs (`git-ref-update-cas-v1`, `git-object-oid-integrity-v1`, `git-index-stage-conflict-v1`, `git-merge-base-ancestry-v1`, `git-refname-validation-v1`), reference conforming runs, known-bad implementations, and adversarial controls.
- **Changed factor**: Addition of pure-Rust module `src/formal_git.rs`, CLI subcommand `qualify-formal-git --out NEW_DIRECTORY`, formal-vs-runtime differential checker, embargo gate, adversarial controls, and mutation suite.

## Metric Meanings, Bounds, and Limitations

- **Execution mode boundary**: Pure-Rust qualification executes in `bounded_contract_harness` mode (`unsafe_code = "forbid"`, zero external dependencies, zero copied Lean 4 proof runner). Both the Lean 4 binary (`unavailable_external_runtime`) and the upstream `formal-git` corpus (`unreleased_embargoed`) are explicitly reported as unavailable/embargoed and never fabricated or collapsed to `Accepted` or `0`.
- **Ownership boundary**: Compiler Lab owns Lean 4 proof-backend qualification; Environment Lab owns the task/checker contract, release-gate validation, and non-collapsing differential receipt accounting.
- **Public contract fixture boundary**: The 5 git-operation specs are Environment Lab's owned public contract-qualification fixtures, explicitly distinct from the unreleased upstream `formal-git` >10k corpus.

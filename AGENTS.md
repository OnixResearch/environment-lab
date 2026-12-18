# Working in Environment Lab

Build bounded, reproducible comparisons of task environments and evaluators. Read the architecture, protocol and pinned source review before changing task semantics or importing an owner adapter.

## Design

- Keep task validation, reference policies, checking and aggregation in a pure Rust core. Keep CLI, JSON, processes, clocks, network and filesystem effects in explicit shells/adapters.
- Define finite task/action/reply/search/resource/time bounds. A proposed task or environment must state its observation and action surface, task identity/generation, success contract and failure population.
- The producer's success flag, reward, process exit code or fluent answer is not independent task acceptance. State the checker's actual trust and execution boundary.
- Preserve unknown, unverified, invalid, failed, cancelled, timed-out and missing results. Metrics must expose their population and denominator. Accepted-only costs cannot be compared across different accepted populations without qualification.
- Separate public development fixtures, protected evaluation data and training experiences. Public authored fixtures establish mechanics, not generalization, contamination resistance or hidden evaluation.
- Distinguish deterministic local repetition, actual environment replay, physical repeatability and statistical replication. None substitutes for another.

## Ownership

RSI Lab owns agent/learning execution and existing task-environment clients. Compiler Lab owns compiler and formal-backend qualification. Systems Lab owns composition comparisons. Environment Lab can consume exact source-bound receipts; it does not replace the source owner's execution, sandbox or acceptance authority. Data Lab may curate observed experiences under an explicit access contract; it must not acquire protected evaluator answers through an implicit shared artifact.

Inspect pinned implementation, not only plans or issues. Source inspection is not executed integration. Do not copy a production runtime, verifier or sandbox into a seed to imply a complete adapter.

## Changes and evidence

For a semantic change, update the OpenSpec proposal/design/requirements/tasks before implementation. State the hypothesis, baseline, common inputs, changed factor, metric meanings, bounds and limitations. Update completion checkboxes only from observed evidence.

Use `cargo fmt --all --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` and the bounded benchmark. Use `nix flake check --no-update-lock-file` when available and record executed platform scope. Test important invariants and adversarial cases without mirroring the implementation or expanding tests without a concrete risk.

Write outputs into fresh directories and create an empty `COMPLETE` marker last. Retain compact reviewed evidence with exact provenance; keep ordinary runs under ignored `runs/`. No secrets, unrestricted private endpoints or unbounded logs belong in evidence.

## Engineering & Code-Quality Invariants

- **Move bug classes to compile-time errors**: Whenever fixing a runtime bug caused by a silent fallback (`sentinel_fallback`), wildcard catch-all (`_ =>`), implicit placeholder default (`explicit_defaults`), ignored `Result` / `#[must_use]` return value (`ignored_result`), unbounded buffer/collection growth (`unbounded_collection_growth`), stringly-typed dispatch, or swapped primitive arguments (`ambiguous_params`, `numeric_units`), encode the invariant in the type system so the bug class cannot compile again (exhaustive `match` over typed enums without silent wildcards, `const` invariant assertions, `#[must_use]` on fallible APIs, domain newtypes, explicit constructors, and bounded capacities).
- **Never paper over safety lints with suppressions**: Do not add new `#[allow(...)]` suppressions for bug-class lints (`catch_all_on_enum`, `foreign_enum_catch_all`, `state_machine_exhaustiveness`, `sentinel_fallback`, `ignored_result`, `unbounded_collection_growth`, `explicit_defaults`, `no_unwrap`, `no_panic`, `unchecked_narrowing`, `raw_arithmetic_overflow`). When touching a file with legacy suppressions, burn them down by fixing the root cause; once a lint reaches zero across a workspace, add it to the repo's CI / Octet forbidden-suppression ban list with a negative self-test.
- **Extract toward hexagonal / FCIS & share pure cores**: Whenever fixing a bug or editing a file, look for pure domain logic, state transitions, wire/data facts, or policies that can be extracted into a framework-free Functional Core behind explicit hexagonal ports/adapters (checked with Vein structural seams and Octet `core_source_scopes`). Share pure cores across components (e.g., server & client) instead of duplicating wire constants or rules, and keep the base runtime a composable engine with domain features built as plugins over engine ports.
- **Ratchet structural & concurrency bounds downward**: Treat schedule/concurrency ceilings (exclusive systems, sync barriers), structural seam ceilings (Vein), and file-size god-module boundaries as one-way ratchets — never raise a ceiling to work around a feature; instead convert to typed/parallel boundaries or decompose into cohesive submodules and tighten the ceiling constant when lowered.
- **Determinism at the core, effects at the shell**: Keep wall-clock time (`ambient_clock`), randomness (`ambient_random`), environment variables (`ambient_env`), and I/O at the imperative shell behind explicit ports/resources so pure cores remain deterministic and unit-testable without mocks, sockets, or GPUs.

## Cross-Repo Rising-Tide Mandate

- **Never work around upstream bugs locally — fix them upstream:** Whenever an experiment, workflow, or integration uncovers a bug, missing primitive, performance bottleneck, or ergonomic gap in any of our repositories (`OnixResearch/*`, `onixcomputer/*`, `brittonr/*` — including `lattice`, `kiln`, `mneme`, `cairn`, `vein`, `octet`, `noble-lang`, `onix-core`, `OnixOS`, `rsi-lab`, and all `*-lab` repos), spawn a dedicated swarm worker (with a narrow Kiln claim) to fix it upstream in that repository with regression tests and merge to `main`, then immediately update the consuming repository and verify end-to-end.
- **No silent local workarounds:** Do not leave permanent monkey-patches or copy-pasted fallbacks in one repo for defects that belong in another owned repo; every improvement compounds across the entire ecosystem (*rising tides raise all ships*).

## Lattice-First Orchestration Mandate

- **Orchestrate multi-step & multi-lab workflows in Lattice (`*.ncl`), not Python or Bash glue:** Whenever a workflow chains two or more stages, invokes multiple `OnixResearch/*-lab` or fleet binaries, fans out parallel checks/arms, or branches on pass/fail/promotion gates, author and run it as a typed **Lattice Nickel DAG (`*.ncl`)** via `lattice` (calling compiled Rust CLIs directly from Lattice nodes, using native `Condition`, `Merge(All)`, and `Merge(First)` edges) rather than writing sequential Python or Bash orchestrator scripts.
- **Keep leaf helpers thin and atomic:** Python or shell scripts are strictly for single-node atomic compute/adapters (e.g., thin JSON formatting, GPU worker kernels, or single-stage unit logic), never for multi-stage pipeline orchestration, ad-hoc retry loops, or stringing together multiple lab tools.
- **Fix Lattice upstream when orchestration hits a gap:** If a workflow cannot be expressed cleanly in Lattice (e.g., missing node policy, timeout/resume behavior, or conditional merge edge case), apply the **Cross-Repo Rising-Tide Mandate** — fix it upstream in `OnixResearch/lattice` with regression tests and merge to `main` instead of falling back to Python/Bash orchestration.

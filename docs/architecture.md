# Architecture and ownership

## Pure task core

`Task` declares a finite directed graph, start and goal nodes, positive edge costs, generation, maximum actions and cost budget. `Candidate` supplies an exact task/generation binding and complete node sequence. Its success claim is recorded but never trusted.

The solver emits at most one candidate. The checker then validates that candidate through a separate code path. It recomputes directed-edge costs and contract satisfaction without calling either solver. Both components share the task data structure and execute in the same process. This separation makes disagreement inspectable; it is not a process-security boundary, independent implementation, theorem or proof of checker completeness.

`compare` retains every task row and disjoint accepted/rejected/no-candidate counts. The CLI selects the fixed fixture, serializes inputs/results, and publishes a new directory. There is no external task loader or executable adapter API yet.

## Existing owners

| Owner | Responsibility retained there | Environment Lab contribution |
| --- | --- | --- |
| [RSI Lab](https://github.com/OnixResearch/rsi-lab) | Agent runtime, environment process client, task execution, learning/curriculum/replay and policy experiments | Compare task contracts and checker behavior; later consume qualified adapters |
| [Compiler Lab](https://github.com/OnixResearch/compiler-lab) | Compiler, runtime, formal-backend and oracle qualification | Reuse exact outcome semantics for a bounded executable-task family |
| [Systems Lab](https://github.com/OnixResearch/systems-lab) | Admission, shared execution and recovery comparisons | Supply checked task populations for whole-task measurements |
| [Memory Lab](https://github.com/OnixResearch/memory-lab) | Memory retrieval/update/consolidation comparisons | Supply a task whose outcome is independently checked, once integrated |
| [Data Lab](https://github.com/OnixResearch/data-lab) | Experience selection and curation comparisons | Separate observed task experience from protected evaluator artifacts |
| Environment Lab | Environment/evaluator design, qualification and comparative task evidence | Own fixtures and experiment protocols, not production dispatch or acceptance |

These boundaries are proposals for collaboration. The local route experiment, the RSI protected evaluator / single-use lockbox boundary (`#1`, `#2`, `#3`, `#5`, `#10`), and the two-consumer checked task-family comparison (`#4`, `src/consumers.rs`) are implemented in pure Rust; live GPU/model execution remains exclusively in RSI Lab. The [source review](source-review.md) records exact pinned revisions examined.

## Two-Consumer Checked Task Family (`#4`)

`src/consumers.rs` exercises ONE frozen `nontrivial_local_vs_remote` task family (`populations/two-consumer-nontrivial-v1/`, pinned to `OnixResearch/rsi-lab @ 7034de13`) and ONE independent pure-Rust checker (`src/rsi.rs::check_rsi_episode`) across two named, pinned lab consumer profiles:

- **Profile A (`rsi-python-sim`)**: `rwkv_clm_adapter.sim.world.World` (`rust_parity_defer = true`, `comm = "rules"`, `timeout_ms = 1000`, uniform `budget = 58`, Wave E `20261122-beyond-rules-r1-val` + shared `32`-scenario cross-consumer execution).
- **Profile B (`rsi-live-rust-eval`)**: `crates/swarm-core/src/eval.rs @ 0736fdc6` (compiled `swarm` binary `0958dffb…`) + `python/scripts/sealed_runtime_eval.py @ 7034de13` (`triton_pin` `31b2b1ce…`, `0` misses / `0` rewritten), covering both `--deterministic-eval` `1000 ms` (`4b`) and production `120000 ms` (`4c`).

Because the two consumers diverge concretely in clock scale (`SimClock` `16–836 ms` vs. Live-Rust `1,153–3,655 ms`), budget policy (uniform `58` vs. unbounded multi + matched solo), peer execution drivers (`rules_comm` vs. real RWKV teammates), and answer witness storage (`World` replay vs. `eval.jsonl` + `local-trace.jsonl`), **both profile adapters remain local**; only the product-neutral receipt, independent checker, outcome taxonomy, and exact paired statistics core is shared.

## RSI Protected Evaluator & Lockbox Boundary

`src/sha256.rs`, `src/json.rs`, `src/receipt.rs`, `src/stats.rs`, and `src/rsi.rs` extend the pure-Rust core with zero external dependencies:

- **Versioned receipts (`environment-lab.receipt.v2`)**: bind task, environment, checker, producer/consumer revisions (`OnixResearch/rsi-lab @ 8948b339cef809ab329aa8d6fe97968ffa9f9678`), observation/action surfaces, effective limits (`timeout_ms=1000`, `budget=58`, `max_events=4096`, `max_depth=16`, `max_payload_bytes=4 MiB`), acceptance contract, and the disjoint 8-state outcome taxonomy (`accepted`, `rejected`, `failed`, `timed_out`, `cancelled`, `invalid`, `unverified`, `unknown`).
- **Protected split separation**: `populations/envlab-nontrivial-lockbox-v1/`, `populations/envlab-nontrivial-lockbox-v2/`, `populations/envlab-nontrivial-lockbox-v3/`, and `populations/envlab-nontrivial-lockbox-v4/` (all spent, `status = "consumed"`) hold public manifests, ledgers, and `public_tasks.json` (with `tasks[*].expected` stripped to `{}`); `protected/envlab-nontrivial-lockbox-v{1,2,3,4}/` hold `sealed_contracts.json` and captured reference traces separately.
- **Single-use lockbox & aggregate-only disclosure**: `grade-rsi-submission` independently checks every episode against sealed contracts (never trusting `claimed_all_correct`), enforces single-use consumption via `--lockbox-ledger`, and runs a leakage firewall before emitting aggregate paired counts, exact denominators, and exact paired `p`-values.
- **Trust boundary**: same-repo `protected/` establishes artifact/API separation and single-use ledger enforcement; stronger secrecy requires holding `--sealed-dir` on an evaluator-only host.

## Bounded Contract Harnesses (`#6`, `#7`, `#8`, `#9`, `#11`, `#14`)

`src/native_repair.rs`, `src/swe_serve.rs`, `src/chronological.rs`, `src/formal_git.rs`, `src/web_observation.rs`, and `src/epistemic_foraging.rs` extend the pure-Rust core with six independent task/checker qualification suites while strictly preserving the boundary between `bounded_contract_harness` and `unavailable_external_runtime`:

- **Native C/C++ repair (`#6`, `qualify-native-repair`)**: freezes 5 owned C11 repair tasks (zero undefined data-race oracles), qualifies an independent checker against `31` positive/negative/ByteAsk/Compiler-Lab controls and `8` planted mutants, and keeps live `gcc`/`clang`/`ASan`/`gdb`/`rr` execution explicitly `unavailable_external_runtime`.
- **SWE-Serve CPU contract (`#7`, `qualify-swe-serve`)**: pins `NVIDIA/swe-serve @ 84d8fd92` task `ss-sgl24932` (cap `<= 3` CPU tasks), separates Apache-2.0 harness licensing from task/dependency/model/image terms, treats upstream README figures as non-gating `unverified_upstream_claim` entries, enforces `process_limits_prove_sandbox_isolation = false`, never counts unavailable container runtime or setup failure as no-op rejection, and kills `8/8` mutants.
- **Chronological observation contracts (`#8`, `compare-chronological-observations`)**: validates strict chronological cutoffs, exact repo/base/diff-snapshot/blob SHA-256 bindings (refusing silent stale-blob retargeting), UTF-16 surrogate-pair coordinates, untrusted-data isolation, budget truncation manifests, and failed-delivery draft retention across a 3-arm comparison grounded in `#6` tasks, deferring production adoption (`defer_adoption_pending_live_model_trials`) until live model trials execute.
- **Formal-git differential contract (`#9`, `qualify-formal-git`)**: enforces the upstream public-release and security-disclosure embargo gate (`EmbargoedUpstreamCorpus`), copies zero proof runners, separates formal Lean certificate verdicts from runtime differential witnesses (`oracle_matrix.rs` pattern), kills `5/5` known-bad git implementations and `8/8` mutants, and emits `unavailable_lean_binary` (`OutcomeKind::Unknown`) when Lean 4 is absent.
- **Web-page observation formats (`#11`, `compare-web-observations`)**: freezes 6 localhost HTML pages with hand-written required-fact, actionable-element, and forbidden-content manifests (`web-observation-corpus-v1`), pins `nhrbuilds/flashbrowse @ c5f1d4d2` (`Apache-2.0`, zero copied code, non-gating unverified X/README claims), measures bytes and tokens under one fixed named tokenizer (`envlab-wordpunct-v1`) rather than a 4-character estimate, checks 2-run byte-identity before comparison, scores `raw_html`, `cdp_full_axtree`, and `flashbrowse_axtree` independently (`18/18` controls, `9/9` killed mutants, all 8 `environment-lab.receipt.v2` outcome states exercised), stays strictly model-free and default-off, and keeps live Chrome + `flashbrowse` localhost execution explicitly `unavailable_external_runtime`.
- **Epistemic-foraging benchmark (`#14`, `qualify-epistemic-foraging`)**: generates deterministic zero-overlap dev (`32`) and sealed single-use held-out (`48`) hidden-state splits (`epistemic-foraging-v1`), exports stripped public tasks (`expected: {}`) guarded by a zero-leak firewall, enforces single-use lockbox consumption via `LockboxLedger`, evaluates `blind_commit_baseline`, `dark_room_stagnation_control`, `over_query_budget_exhaustion_control`, `stale_retracted_trap_control`, and `epistemic_forager_oracle` through an independent locked checker with explicit anti-Dark-Room stagnation and `mneme`-style retraction-trap enforcement (`21/21` controls, `9/9` killed mutants, all 8 `environment-lab.receipt.v2` outcome states exercised, `phenomenal_consciousness_claim = false`), and records live external memory runtime as `unavailable_external_runtime`. `seal-epistemic-foraging-lockbox [--lockbox-id ID]` seals the single-use blind lockboxes `envlab-epistemic-foraging-lockbox-v1` (spent), `envlab-epistemic-foraging-lockbox-v2` (spent, `59821101..=59821108`, `8 x 12 = 96`, `status = "consumed"`), and `envlab-epistemic-foraging-lockbox-v3` (spent, `69821101..=69821108`, `8 x 12 = 96`, `status = "consumed"`); export, grade and oracle take the population from `--population-dir`.

## Future adapter shape

An adapter must preserve task/environment/checker revisions, request and attempt identity, effective action/time/output limits, visible observations and privileged evaluator data separately. A lost response can represent an uncertain external effect; replay or retry must use the owner's recovery contract. Cancellation requested is not termination observed.

An environment process controls its actual sandbox. A checker must identify what it trusts: candidate bytes, pinned task data, observed execution, an owner receipt, an independent reference implementation or a checked certificate. A result valid under one layer must not silently acquire a stronger claim.

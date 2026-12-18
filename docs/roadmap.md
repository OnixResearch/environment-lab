# Research roadmap

## Seed

Make a task contract and its evaluator inspectable. Compare two bounded policies over the same public graph tasks, retain every candidate and verdict, and exercise forged/malformed traces independently of policy outputs. This establishes mechanics without claiming generalization or a secure evaluation service.

## Follow-up sequence

1. Version the task/environment/checker receipt and its trust boundary. Preserve complete populations, generations and unknown outcomes.
2. Qualify checkers against explicit positive, negative and mutation corpora, including an independently implemented route reference. Measure false acceptance and rejection on that finite corpus.
3. Consume one bounded RSI-owned environment adapter with exact execution and cleanup evidence. The existing runtime remains the execution authority.
4. Exercise one task family with a second consumer, using Compiler Lab's existing oracle/witness semantics where applicable. Extract reusable code only after actual consumer agreement.
5. Design and test protected evaluation partitions and experience export with Data Lab. Public development fixtures remain public; any hidden-evaluation claim needs real access separation and leakage tests.

The first two tracks define the evidence needed by the adapter and reuse pilots. Protected data boundaries can be designed in parallel but must be exercised before any held-out or learning-transfer claim. No issue implies its upstream adapter already exists.

## Filed follow-up issues

| Issue | Scope |
| --- | --- |
| [#1](https://github.com/OnixResearch/environment-lab/issues/1) | Version task, environment and checker receipts with explicit trust boundaries |
| [#2](https://github.com/OnixResearch/environment-lab/issues/2) | Qualify task checkers with independent references and adversarial result corpora |
| [#3](https://github.com/OnixResearch/environment-lab/issues/3) | Consume one bounded RSI-owned environment adapter with checked outcomes |
| [#4](https://github.com/OnixResearch/environment-lab/issues/4) | Demonstrate one checked task family across two existing lab consumers |
| [#5](https://github.com/OnixResearch/environment-lab/issues/5) | Separate protected evaluation artifacts from exported learning experiences |
| [#10](https://github.com/OnixResearch/environment-lab/issues/10) | Hold RSI Lab's harder-distribution evaluation pool (`envlab-nontrivial-lockbox-v1`), lockbox and `rules.py` / `always_prefer_request` baselines |
| [#6](https://github.com/OnixResearch/environment-lab/issues/6) | Freeze native C/C++ repair tasks and qualify independent outcomes for typed debugger tools |
| [#7](https://github.com/OnixResearch/environment-lab/issues/7) | Qualify a bounded SWE-Serve CPU task (`ss-sgl24932`) and independent checker contract before agent comparisons |
| [#8](https://github.com/OnixResearch/environment-lab/issues/8) | Compare source-bound chronological observations with transcript-only coding tasks |
| [#9](https://github.com/OnixResearch/environment-lab/issues/9) | Formal-git Lean model reference, embargo gate, and differential git checker contract |
| [#11](https://github.com/OnixResearch/environment-lab/issues/11) | Compare web-page observation formats (`raw_html`, `cdp_full_axtree`, `flashbrowse_axtree`) by independently checked content, addressability, forbidden-content absence, fixed named tokenizer, and 2-run byte-identity |
| [#14](https://github.com/OnixResearch/environment-lab/issues/14) | Epistemic-foraging benchmark with explicit information-gathering actions (`QueryPeer`, `QueryMemory` retraction traps, `ProbeTool`), uncertainty budgets, stripped public-task export (`expected: {}`), single-use held-out split, and anti-Dark-Room stagnation check |

Issues `#1`, `#2`, `#3`, `#5`, and `#10` are implemented in the pure-Rust RSI protected evaluator and single-use lockbox (`openspec/changes/rsi-protected-evaluator/`), with retained qualification evidence under `evidence/rsi-protected-evaluator/`. Issue `#4` is implemented across two executed RSI Lab consumer profiles (`rsi-python-sim` and `rsi-live-rust-eval`, `openspec/changes/two-consumer-checked-family/`), with retained evidence under `evidence/two-consumer-checked-family/` and local profile adapters retained where requirements diverge; Compiler Lab / Noble MM0 oracle integration remains follow-on work owned by Compiler Lab `#220` and Noble `#127`.

Issues `#6`, `#7`, `#8`, `#9`, `#11`, and `#14` are implemented as pure-Rust bounded contract harnesses and independent checker qualification suites (`src/native_repair.rs`, `src/swe_serve.rs`, `src/chronological.rs`, `src/formal_git.rs`, `src/web_observation.rs`, `src/epistemic_foraging.rs`), each preserving strict separation between `bounded_contract_harness` and `unavailable_external_runtime` (live native toolchains/debuggers, Docker/Harbor/SGLang containers, live LLM/audio trials, Lean 4 binaries / embargoed `formal-git` corpus, live Chrome/`flashbrowse` localhost captures, and live external `mneme` memory runtimes are never fabricated or collapsed to passing outcomes), with retained evidence under `evidence/native-repair-qualification/`, `evidence/swe-serve-cpu-contract/`, `evidence/chronological-observation-contracts/`, `evidence/formal-git-contract/`, `evidence/web-observation-formats/`, and `evidence/epistemic-foraging/`.

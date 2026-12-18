# Web-Page Observation Format Comparison by Checked Content (`#11`)

## Why

GitHub issue `#11` examines claims around compressed accessibility-tree observations for web agents — specifically `nhrbuilds/flashbrowse @ c5f1d4d2e1adf33d10ace647e76e3aba85d4e113` (`Apache-2.0`, created 2026-11-07), whose author posted on X (`2026-11-22`, 9:12 AM EST) claiming a reduction from 131,319 raw HTML tokens to 1,719 compressed tokens (23x fewer than Puppeteer), and whose pinned `README.md` reports 1,215 tokens for a local 30-row, 60-link table page versus 21,817 for Puppeteer and 8,589 for Playwright under a naive 1-token-per-4-characters estimate. Crucially, the pinned `README.md` also notes that the payload grew from an earlier 813 tokens because the compressor had been dropping table cells: the smaller token count reflected missing content rather than better compression.

Token count alone does not establish whether an observation retains the facts and addressable controls a task requires or excludes content that must stay absent (`display:none`, `visibility:hidden`, `aria-hidden`, `inert`, `hidden`). Environment Lab already separates what an agent can observe from an independent checker that establishes the result without trusting producer claims.

## Hypothesis and Comparison Structure

- **Hypothesis**: Freezing a small localhost web-page corpus with hand-written content/actionability/forbidden-content manifests, measuring observation size with one fixed, named tokenizer (`envlab-wordpunct-v1`) rather than a 4-character estimate, requiring two-run byte-identity before comparison, and scoring every observation (`raw_html`, `cdp_full_axtree`, `flashbrowse_axtree`) through an independent pure-Rust checker will:
  1. Expose dropped table cells, truncated long rows (`MAX_NAME_CHARS = 120` in `formatter.rs`), missing same-origin iframe content, unaddressable actions (missing or duplicate emitted IDs, wrong role), and forbidden hidden-content leaks (`display:none`, `visibility:hidden`, `aria-hidden`, `inert`, `hidden`) with exact recall and false-inclusion denominators;
  2. Surface capture nondeterminism (`run1_sha256 != run2_sha256`) as `Unverified` before any format comparison;
  3. Preserve capture build/launch failures, timeouts, cancellations, and unavailable live browser/flashbrowse runtimes as complete row outcomes in the `environment-lab.receipt.v2` 8-state taxonomy (never dropped and never coerced to `accepted` or `0`);
  4. Keep the experiment strictly model-free, default-off, and non-adopting (zero live public browsing, zero stealth/MCP/network-interception testing, zero copied flashbrowse code, zero product adoption).
- **Baseline**: `raw_html` (raw outer HTML document) alongside `cdp_full_axtree` (full CDP `Accessibility.getFullAXTree` JSON) compared against `flashbrowse_axtree` (`--format axtree --resource-policy agent-default` compressed line format).
- **Common inputs**: Six frozen localhost HTML pages (`web-observation-corpus-v1`) — long table, form with labelled and unlabelled inputs, nested navigation, active modal over inert background, off-screen & `aria-hidden`/`display:none`/`visibility:hidden` page, and same-origin embedded iframe — each paired with a hand-written manifest of required facts, required actionable elements (role + accessible name + emitted-ID addressability), and forbidden contents.
- **Changed factor**: Addition of pure-Rust module `src/web_observation.rs`, fixed named tokenizer `envlab-wordpunct-v1`, independent format-aware content/actionability/forbidden-content checker, CLI subcommand `compare-web-observations --out NEW_DIRECTORY`, 18 adversarial & boundary controls, and 9 killed checker mutants.

## Metric Meanings, Bounds, and Limitations

- **Execution mode boundary**: Pure-Rust execution runs in `bounded_contract_harness` mode (`unsafe_code = "forbid"`, zero external dependencies, zero copied flashbrowse code, zero processes, clocks, or network calls in the core). Live pinned Chrome + `flashbrowse` localhost capture execution is explicitly recorded as `unavailable_external_runtime` and NEVER fabricated or substituted by deterministic contract-fixture observations.
- **Model-free & non-goal boundary**: No agent or LLM is run (`model_execution_status = "model_free_non_goal"`). Upstream X/README token tables (131,319 -> 1,719; 1,215 vs 21,817 vs 8,589; real-site tables) are preserved strictly as non-gating `unverified_author_claims` and are NOT reproduction targets.
- **Public development fixture boundary**: All six frozen HTML pages and manifests are public authored development fixtures separate from protected evaluation splits (`#1`, `#2`, `#5`).
- **Adoption boundary**: Adoption in any product repo is explicitly out of scope (`adoption_decision = "no_product_adoption_observation_checker_only"`).

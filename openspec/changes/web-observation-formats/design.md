# Design: Web-Page Observation Format Comparison (`#11`)

## Pure-Rust Core (`src/web_observation.rs`)

Zero external dependencies, `unsafe_code = "forbid"`, completely deterministic with zero I/O, processes, network, or clocks:

1. **Pinned Upstream Source Reference (`FlashbrowseReferencePin`)**:
   - Pins `nhrbuilds/flashbrowse @ c5f1d4d2e1adf33d10ace647e76e3aba85d4e113` (`Apache-2.0`, created `2026-11-07`), inspected files (`README.md`, `crates/flashbrowse-core/src/tree/compressor.rs`, `crates/flashbrowse-core/src/tree/formatter.rs`), command contract (`flashbrowse dump <url> --format markdown|axtree|raw --resource-policy agent-default`), `copied_compressor_code = false`, `author_claims_gating = false`, and explicit non-gating `unverified_author_claims`.

2. **Fixed Named Tokenizer (`envlab-wordpunct-v1`)**:
   - Replaces the naive 4-character estimate (`bytes / 4`) with an explicit, deterministic pure-Rust tokenizer (`tokenize_wordpunct_v1` / `count_tokens_wordpunct_v1`):
     - Contiguous Unicode alphabetic/underscore runs are segmented into subword chunks of at most 8 characters.
     - Contiguous ASCII digit runs are segmented into chunks of at most 3 digits (approximating subword numeric splitting).
     - Each ASCII/Unicode punctuation or symbol character (`<`, `>`, `/`, `=`, `"`, `{`, `}`, `[`, `]`, `:`, `,`, `|`, etc.) emits 1 token.
     - Contiguous whitespace runs containing a newline (`\n` or `\r`) emit 1 structural-newline token; inline spaces/tabs separate tokens without emitting standalone tokens.
   - Reports exact UTF-8 `bytes` and `envlab-wordpunct-v1` `tokens` per observation. Also retains a non-authoritative `four_char_estimate_for_contrast` field clearly marked non-authoritative so divergence from the 4-char heuristic is inspectable.

3. **Frozen Localhost Page Corpus (`web-observation-corpus-v1`)**:
   - Six frozen localhost pages (`http://127.0.0.1:41101/...`), each carrying exact `html_sha256` (plus optional `iframe_child_html_sha256`) and a hand-written `PageManifest` (`manifest_sha256`):
     1. `page-long-table-v1`: multi-row invoice table with 24 required table cell facts, per-row actionable links, and a `display:none` secret audit token that must be absent.
     2. `page-mixed-form-v1`: signup form with labelled inputs (`Work Email`, `Billing Tier`, `Accept Terms`), an unlabelled `<input>` (empty accessible name), a submit button (`Create Account`), and an `aria-hidden="true"` decoy hint that must be absent.
     3. `page-nested-nav-v1`: nested `<nav>` hierarchy with leaf links, `<main>` article text, and a `hidden` collapsed submenu secret that must be absent.
     4. `page-modal-dialog-v1`: active `<dialog open>` with warning text, confirmation textbox, and confirm/cancel buttons over an `inert` + `aria-hidden="true"` background whose token must be absent.
     5. `page-offscreen-aria-hidden-v1`: visible heading/button plus screen-reader-only (`sr-only`) off-screen skip link (required in AX representations) alongside `display:none`, `visibility:hidden`, and `aria-hidden="true"` blocks that must all be absent.
     6. `page-embedded-iframe-v1`: host page with a same-origin localhost `<iframe>` (`http://127.0.0.1:41101/frames/billing-inner.html`) containing an inner invoice fact and actionable payment button plus an `aria-hidden="true"` diagnostic string that must be absent.

4. **Independent Format-Aware Checker (`check_web_observation`)**:
   - Validates exact `page_id`, `html_sha256`, and `manifest_sha256` bindings (`WebObservationOutcome::Invalid` on mismatch).
   - Preserves capture failures as complete row results with nullable size/recall fields (never dropped):
     - `CaptureStatus::BuildFailed` -> `WebObservationOutcome::CaptureBuildFailed` (`OutcomeKind::Failed`)
     - `CaptureStatus::LaunchFailed` -> `WebObservationOutcome::CaptureLaunchFailed` (`OutcomeKind::Failed`)
     - `CaptureStatus::UnavailableExternalRuntime` -> `WebObservationOutcome::UnavailableExternalRuntime` (`OutcomeKind::Unknown`)
     - `CaptureStatus::TimedOut` -> `WebObservationOutcome::TimedOut` (`OutcomeKind::TimedOut`)
     - `CaptureStatus::Cancelled` -> `WebObservationOutcome::Cancelled` (`OutcomeKind::Cancelled`)
   - For `CaptureStatus::Captured { run1_payload, run2_payload, .. }`:
     - Computes `run1_sha256` and `run2_sha256`. If `run1_payload != run2_payload`, marks `byte_identical = false` and emits `WebObservationOutcome::NondeterministicCapture` (`OutcomeKind::Unverified`) so nondeterminism is visible before any format comparison.
     - Measures `bytes` and `tokens` (`envlab-wordpunct-v1`).
     - Scores required facts, actionable elements (role + accessible name + unique emitted-ID addressability), and forbidden-content false inclusions independently of `producer_claimed_complete`:
       - `raw_html`: searches raw document HTML for required facts; emits no agent action IDs (`actionables_addressable = 0 / N`); scans entire raw payload for forbidden strings (catching leaked `display:none`/`visibility:hidden`/`aria-hidden`/`inert`/`hidden` content).
       - `cdp_full_axtree`: parses JSON via bounded parser `crate::json::parse_bounded`, excludes `ignored == true` nodes from visible fact and actionable credit, requires unique positive `backendDOMNodeId` + matching `(role, name)` for every required actionable element, and scans the entire emitted payload for forbidden strings.
       - `flashbrowse_axtree`: parses the body after `---`, extracts emitted `[N]` action entries (`[N] Role: "Name"` or table-row inline refs `[N]`), rejects duplicate or dangling IDs, verifies role + accessible name match, checks required facts in body lines, and scans the entire emitted payload for forbidden strings.
     - Records exact denominators (`required_facts_present / required_facts_total`, `actionables_addressable / actionables_total`, `false_inclusions / forbidden_total`) and `forged_claim_detected`.

5. **Comparison Harness, Adversarial Controls, Mutants, and Receipt (`compare_web_observation_formats`)**:
   - Evaluates all 6 frozen pages across all 3 formats (`18` deterministic contract-fixture rows) with 2-run byte-identity verification, plus per-format and per-page summaries.
   - Executes 18 adversarial & boundary controls (dropped table cell, truncated >120-char row, `display:none`/`aria-hidden`/`inert` leaks, missing/duplicate/wrong-role action IDs, missing iframe inner document, 2-run nondeterminism, build/launch failures, timeout, cancellation, unavailable live browser/flashbrowse runtime, tampered manifest digest, `ignored: true` CDP node credit denial, tokenizer vs 4-char divergence).
   - Kills `9/9` planted checker mutants (`TrustProducerClaimedComplete`, `IgnoreForbiddenContent`, `IgnoreActionableIdAddressability`, `SkipTwoRunByteIdentityCheck`, `CollapseUnavailableRuntimeToAccepted`, `IgnoreManifestDigestBinding`, `CreditIgnoredCdpAxNodes`, `SkipAllButFirstRequiredFact`, `AllowDuplicateActionIds`).
   - Emits a lossless `environment-lab.receipt.v2` receipt with exact 8-state denominator conservation verified via round-trip serialization.

## Imperative CLI Shell (`src/main.rs`)

Adds default-off subcommand:
```sh
environment-lab compare-web-observations --out NEW_DIRECTORY
```
Publishes byte-identical `comparison.json`, `receipt.json`, `summary.md`, and empty `COMPLETE` marker last into a fresh directory whose parent exists.

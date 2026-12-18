# Web-Page Observation Format Comparison Requirements (`#11`)

## Requirement: frozen localhost page corpus with hand-written manifests

Environment Lab SHALL freeze a finite localhost page corpus (`web-observation-corpus-v1`) covering a long table, a form with labelled and unlabelled inputs, nested navigation, a modal dialog over an inert background, off-screen and `aria-hidden`/`display:none`/`visibility:hidden` content, and a same-origin embedded iframe. Every page SHALL carry content hashes and a hand-written manifest enumerating required facts (including every table cell value), required actionable elements with role and accessible name, and forbidden contents that must be absent.

## Requirement: fixed named tokenizer and byte reporting

Observation size SHALL be reported in UTF-8 bytes and tokens counted by one fixed, named tokenizer (`envlab-wordpunct-v1`) rather than a 4-character estimate.

## Requirement: independent content, addressability, and forbidden-content checking

An independent checker SHALL score each observation (`raw_html`, `cdp_full_axtree`, `flashbrowse_axtree`) against the page manifest without trusting producer completeness claims or token counts:
- Required facts present with exact recall denominators;
- Actionable elements addressable by a unique emitted ID matching role and accessible name with exact denominators;
- Forbidden content absent across the emitted observation with exact false-inclusion denominators;
- `ignored: true` CDP accessibility nodes SHALL NOT satisfy required facts or actionable elements.

## Requirement: two-run byte-identity check before comparison

Every captured observation SHALL record two capture runs and check whether they are byte-identical (`run1_sha256 == run2_sha256`). Divergent runs SHALL be classified as `nondeterministic_capture` (`OutcomeKind::Unverified`) so nondeterminism is visible before any comparison.

## Requirement: model-free, default-off, honest failure and runtime-boundary accounting

The comparison SHALL remain model-free and default-off, with zero live public-site browsing, zero stealth/MCP/network-interception testing, zero copied flashbrowse code, and zero product adoption. Capture build failures, launch failures, timeouts, cancellations, and unavailable live Chrome/`flashbrowse` runtimes SHALL be retained as complete row results in the `environment-lab.receipt.v2` 8-state taxonomy and SHALL NEVER be dropped or collapsed to `accepted` or `0`.

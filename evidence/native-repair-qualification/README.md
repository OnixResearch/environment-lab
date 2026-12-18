# Native C/C++ Repair Qualification Evidence (`#6`)

Executed with pinned Rust `1.85.1` (`nix (Nix) 2.36.0` on `x86_64-linux`). [manifest.json](manifest.json) binds exact source and artifact SHA-256 digests.

## Observed validation

| Check | Observed result |
| --- | --- |
| `cargo fmt --all -- --check` | Passed |
| `cargo clippy --locked --all-targets -- -D warnings` | Passed (0 warnings) |
| `cargo test --locked --all-targets` | 40 passed (28 existing + 12 new across `#6`/`#7`/`#8`/`#9`) |
| `cargo test --locked --doc` | Passed |
| `nix flake check --no-update-lock-file --option builders ''` (`x86_64-linux`) | Passed (`package-and-tests` and `rust-quality`) |
| Two repeated `qualify-native-repair` runs | All 4 emitted artifacts byte-identical (`diff -ru` exit 0) |

## Scope & qualification summary

- Execution mode: `bounded_contract_harness`; live `gcc`/`clang`/`ASan`/`gdb`/`rr`/ByteAsk MCP execution is explicitly `unavailable_external_runtime` and never collapsed to `accepted` or `0`.
- Frozen population: 5 owned C11 repair tasks (`native-build-failure-v1`, `native-wrong-functional-v1`, `native-memory-oob-v1`, `native-debugger-replay-v1`, `native-bounded-perf-v1`) with pinned initial source SHA-256, zero undefined C data-race oracles, and authoritative expectations withheld from public task views.
- Controls: `31/31` passed (`5` positive valid repairs, `5` plausible incorrect repairs, `21` adversarial/ByteAsk/Compiler-Lab controls covering forged success text, compile/sanitizer-only narrow observations, `record_ok_replay_failed`, dead debugger session wrapped as `PASS`, unrelated setup failure isolated from defect detection, MCP `isError=false` carrying `FAIL`/`NO_CLAIM`/`APPROXIMATE`, missing content binding, truncation, unavailable capabilities, timeout, cancellation, stale source/binary/session/attempt, omitted required test, and functional-before-perf gating).
- Denominator conservation: `planned = 31 == sum(all 11 disjoint native outcomes)`, `0` false accepts, `0` false rejects, `8/8` mutants killed, `31/31` fresh checker replay matches, `environment-lab.receipt.v2` round-trip verified.

## Retained artifacts

- [qualification.json](qualification.json) — complete machine-readable qualification report.
- [receipt.json](receipt.json) — versioned `environment-lab.receipt.v2` receipt with 8-state outcome counts.
- [summary.md](summary.md) — human-readable qualification summary.
- [manifest.json](manifest.json) — exact source and artifact SHA-256 manifest.
- `COMPLETE` — empty marker created last after all artifacts finished.

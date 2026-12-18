# Native C/C++ Repair Qualification Requirements (`#6`)

## Requirement: frozen owned native repair task family

Environment Lab SHALL freeze a bounded population of owned, redistributable C11 repair tasks covering build failure, wrong functional result, deterministic memory error, debugger/replay investigation, and bounded performance with mandatory functional-correctness gating. No task SHALL use undefined C data-race behavior as a deterministic reference oracle.

### Scenario: explicit observation, edit, budget, and provenance binding

Every task SHALL pin its initial source SHA-256, generation, allowed edits, deterministic inputs, expected pre-repair behavior, valid repair digest, plausible incorrect candidate digest, required capabilities, required semantic/regression checks, and finite action/attempt/output/time/memory limits, while keeping authoritative expectations out of public agent task views.

## Requirement: independent outcome checker with non-collapsing taxonomy

The independent checker SHALL NOT treat compiler exit zero, debugger command completion, absence of sanitizer findings, MCP `isError=false`, convincing stdout text, or tool `PASS` alone as repair acceptance.

### Scenario: adversarial controls and ByteAsk/Compiler Lab candidate defect paths

Qualification SHALL verify:
- valid repairs are accepted and plausible incorrect repairs printing convincing success text are rejected;
- record-succeeded followed by replay-failed and dead debugger sessions are independently observed before judging wrapper classification, and unrelated setup failure is classified as `setup_failure` (not defect detection);
- MCP `isError=false` carrying `FAIL`/`NO_CLAIM`/`APPROXIMATE`, missing evidence/content binding, truncation, unavailable capabilities, timeout, cancellation, stale source/replaced binary/replaced session/prior attempt, omitted required test, and valid-but-incomplete test reports are each classified accurately without silent pass coercion;
- bounded performance requires functional correctness before timing and rejects no-change/regression candidates.

## Requirement: exact denominators, mutant killing, fresh replay, and honest runtime scope

Every planned task and control SHALL be accounted for with `planned == sum(all disjoint outcomes)` and lossless `environment-lab.receipt.v2` receipts. All planted checker mutants SHALL be killed with named witnesses. Fresh checker replay SHALL reproduce semantic verdicts from retained candidate artifacts while reporting `bounded_contract_harness` receipt validation separately from `unavailable_external_runtime` live native execution. Unmeasured native cost phases SHALL remain `null` (`unknown`).

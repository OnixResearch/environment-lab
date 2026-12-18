# Formal-Git Lean Model & Differential Checker Requirements (`#9`)

## Requirement: upstream embargo gate and non-gating author claims

Environment Lab SHALL pin the `formal-git` bookmark reference, tag all quoted upstream figures (~30% of Git in Lean 4, >100 defects, >10k differential cases) as unverified non-gating author claims, and block upstream corpus consumption (`EmbargoedUpstreamCorpus`) until both `corpus_public == true` and `security_disclosure_complete == true`.

## Requirement: independent separation of formal certificate and runtime differential verdicts

The checker SHALL evaluate formal certificate verdicts and runtime differential execution verdicts separately without copying any proof runner into Environment Lab.

### Scenario: absent Lean binary never collapses to pass or zero

When no Lean 4 binary is available (`unavailable_external_runtime`), the checker SHALL emit `UnavailableLeanBinary` (`OutcomeKind::Unknown`) rather than `Certified`, `Accepted`, or `0`.

### Scenario: known-bad kills, witness-required divergence, disagreement preservation, and mutant killing

Qualification SHALL catch all 5 known-bad git implementations with distinguishing witnesses (even under forged success claims), classify claimed divergence without a distinguishing witness as `InconclusiveNoWitness`, preserve `CertificateRuntimeDisagreement`, reject stale model pins or mismatched certificate digests, conserve exact denominators across lossless `environment-lab.receipt.v2` receipts, and kill `8/8` planted checker mutants.

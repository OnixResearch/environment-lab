# Implementation tasks

- [x] Document the task/evaluator charter, owner boundaries and pinned source review.
- [x] Specify six tasks, policy tie-breaking, checker precedence and metric populations.
- [x] Implement pure validation, bounded solvers and the separate checker.
- [x] Implement fresh-directory outputs and an empty `COMPLETE` marker last.
- [x] Run local formatting, Clippy and ten tests, including forged candidate and CLI preservation cases.
- [x] Retain the actual repeated-run artifacts and exact validation provenance.
- [x] Execute the pinned Nix checks/build and record remote CI qualification.

All seed tasks above are backed by [retained local and remote validation evidence](../../../evidence/bootstrap/README.md). The roadmap's real adapters, stronger evaluator/lineage/transport qualification and measured comparisons remain follow-on work.

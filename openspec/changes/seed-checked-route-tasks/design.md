# Design

Use pure task/edge/candidate data, two bounded reference solvers and a separate checker. Positive bounded costs and a finite action limit prevent unbounded path search. Both solvers receive identical public input; their distinct computation is not represented as equal measured effort.

Check exact task/generation binding before path content. Bound the candidate path before traversing it. Validate directed edges and recompute cost without trusting claimed success. Preserve nullable measurements and named rejection reasons. Acceptance means feasibility, not optimality.

The CLI alone handles arguments, JSON and filesystem effects. Validate and compute reports before creating a fresh output directory. Write the three content files completely, then create an empty completion marker. Report source revision as unknown until separate provenance binds the build.

See the [protocol](../../../docs/experiment-protocol.md) for metric populations and the [architecture](../../../docs/architecture.md) for owner boundaries.

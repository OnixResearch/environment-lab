# Checked route-task protocol

## Common inputs and policies

The `route-contracts-v1` suite contains six public authored tasks. Each task has a unique safe ASCII ID, positive generation, 1–16 nodes, up to 64 unique directed edges, at most 16 actions and a cost budget no greater than 16,000. Edge cost is an integer from 1 to 1,000. Positive costs and the action limit bound cyclic walks. A zero-action task can accept its start node when start equals goal.

| Task | Intended distinction |
| --- | --- |
| `chain` | Ordinary valid directed path at the exact cost boundary |
| `expensive-shortcut` | One hop exceeds cost budget; a three-hop route satisfies it |
| `equal-hop-cost` | Equal-hop alternatives have different authored costs |
| `unreachable` | Neither solver produces a route |
| `action-limited` | The cheap three-action route exceeds the common two-action limit |
| `already-at-goal` | A one-node path is a valid zero-action, zero-cost result |

Both arms receive identical graphs, authored edge order, identities, action limits and cost budgets. `shortest-hop` uses breadth-first search and takes the first route to the goal, breaking ties by declared edge order. It does not optimize cost. `bounded-min-cost` uses dynamic programming over exact action counts, retaining the least-cost path per node/layer. Across goal labels it chooses lower cost, then fewer actions, then lexicographically smaller node sequence. It does not exceed the task's action bound. The checker, not a solver success flag, applies the cost budget.

Each solver is finite: breadth-first search visits at most 16 nodes; dynamic programming considers at most 16 edge-relaxation layers of at most 64 edges, retaining bounded paths. The two algorithms do different computation. Equal task and action bounds do not imply matched CPU time, memory use or wall-clock effort. There is no such measurement in this seed.

## Checker contract and precedence

The checker first validates the trusted task. It then checks candidate presence, exact task ID, exact generation, nonempty path, action limit, known nodes and initial node, in that order. It walks every directed edge, computes total route cost, checks the terminal goal, and finally applies the cost budget. The first failing condition determines the verdict.

A valid route may be accepted even if `claimed_success` is false. An invalid route is rejected even when that field is true. There is no candidate-supplied cost to trust. Acceptance establishes feasibility under this task contract, not optimality or production authorization.

`NoCandidate` means the reference policy returned no route. It is distinct from a rejected route, and the checker issues no infeasibility certificate. An empty path is invalid. A path consisting only of the start node has zero actions and can be valid when the goal matches.

## Metrics and populations

| Field | Meaning |
| --- | --- |
| Planned | Every suite task, once per policy |
| Accepted | Candidate passed the complete checker contract |
| Rejected | Candidate was present and failed a named condition |
| No candidate | Candidate absent; remains in planned denominator |
| Actions | Path length minus one, present only after identity/length/node/start validation |
| Route cost | Sum of verified edges, present only after all directed edges were checked; may accompany wrong-goal or cost-limit rejection |
| Accepted cost sum/count | Total authored route cost only for accepted tasks, divided by accepted count |

Accepted, rejected and no-candidate are disjoint and cover planned tasks. Missing metrics remain null. Zero accepted count makes its mean undefined. Different accepted populations make accepted-only means incomparable as an efficiency ranking. Costs are authored graph units, not money, tokens, CPU operations or time.

## Publication and provenance

The caller creates the parent directory. The CLI requires a new output directory and writes complete inputs, every candidate/assessment, and a readable summary before creating an empty `COMPLETE` marker. Failed publication can leave an incomplete directory without the marker. Existing directories are refused and never overwritten. Publication completeness is separate from task acceptance and from crash-durable persistence.

Two deterministic runs should emit identical artifact bytes. Suite/checker/package labels are not content hashes. Raw reports explicitly leave source revision unrecorded; retained bootstrap evidence must bind exact source and build inputs. This seed has no stochastic trials or confidence interval.

## Limits and next evidence

All fixture graphs, costs, tasks and checker rules are public. There is no hidden evaluator, contamination barrier, generalization split or model execution. Mutation tests exercise specific negative cases, not every possible checker defect. Future real-task comparisons need independently qualified checkers, protected data handling where applicable, exact adapter/owner identities, finite execution bounds, complete unsuccessful/cancellation/cleanup accounting and repeated measured trials.

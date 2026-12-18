# Environment Lab route-task comparison

Six public authored development tasks; no hidden or held-out split.

| Policy | Accepted/planned | Rejected | No candidate | Accepted route cost sum/count |
| --- | --- | --- | --- | --- |
| shortest-hop | 2/6 | 3 | 1 | 4/2 |
| bounded-min-cost | 4/6 | 1 | 1 | 9/4 |

## Every task outcome

| Policy | Task | Verdict | Verified route cost |
| --- | --- | --- | --- |
| shortest-hop | chain | accepted | 4 |
| shortest-hop | expensive-shortcut | rejected-cost-limit | 9 |
| shortest-hop | equal-hop-cost | rejected-cost-limit | 10 |
| shortest-hop | unreachable | no-candidate | null |
| shortest-hop | action-limited | rejected-cost-limit | 9 |
| shortest-hop | already-at-goal | accepted | 0 |
| bounded-min-cost | chain | accepted | 4 |
| bounded-min-cost | expensive-shortcut | accepted | 3 |
| bounded-min-cost | equal-hop-cost | accepted | 2 |
| bounded-min-cost | unreachable | no-candidate | null |
| bounded-min-cost | action-limited | rejected-cost-limit | 9 |
| bounded-min-cost | already-at-goal | accepted | 0 |

The checker independently recomputes task/generation binding, node and directed-edge validity, start/goal, action limit and cost budget. A candidate's claimed success is informational only. Acceptance means this route satisfies the declared contract; it does not certify optimality. The checker is a separate code path in the same process, not a security boundary or formal proof.

All planned tasks remain represented. Accepted, rejected and no-candidate are disjoint; no-candidate is not a certified infeasibility verdict. Route-cost means authored edge cost, not tokens, money or wall-clock time. The accepted-cost mean uses accepted tasks only and must not be compared as if both arms accepted the same population.

Shortest-hop uses breadth-first search with authored edge-order ties. Bounded-min-cost uses dynamic programming over the action bound, with cost, fewer actions, then lexicographic-path ties. Both see the entire public task. Equal workload/action bounds do not imply equal solver compute or latency. No RSI, Compiler Lab, external environment or model was run.

`inputs.json` retains every task, bound and edge; `results.json` retains each candidate and assessment. Source revision is explicitly unrecorded; suite/package/checker labels are not content hashes. The empty `COMPLETE` marker means artifact publication completed, not that all tasks were accepted.

//! Public authored development tasks, with no secret or held-out split.

use crate::{Edge, Suite, Task};

fn task(
    id: &str,
    node_count: usize,
    start: usize,
    goal: usize,
    max_actions: usize,
    cost_budget: u64,
    edges: &[(usize, usize, u64)],
) -> Task {
    Task {
        id: id.into(),
        generation: 1,
        node_count,
        start,
        goal,
        max_actions,
        cost_budget,
        edges: edges
            .iter()
            .map(|&(from, to, cost)| Edge { from, to, cost })
            .collect(),
    }
}

pub fn route_contracts() -> Suite {
    Suite {
        id: "route-contracts-v1".into(),
        tasks: vec![
            task("chain", 3, 0, 2, 4, 4, &[(0, 1, 2), (1, 2, 2)]),
            task(
                "expensive-shortcut",
                4,
                0,
                3,
                3,
                3,
                &[(0, 3, 9), (0, 1, 1), (1, 2, 1), (2, 3, 1)],
            ),
            task(
                "equal-hop-cost",
                4,
                0,
                3,
                2,
                3,
                &[(0, 1, 5), (1, 3, 5), (0, 2, 1), (2, 3, 1)],
            ),
            task("unreachable", 3, 0, 2, 3, 10, &[(0, 1, 1)]),
            task(
                "action-limited",
                4,
                0,
                3,
                2,
                3,
                &[(0, 3, 9), (0, 1, 1), (1, 2, 1), (2, 3, 1)],
            ),
            task("already-at-goal", 1, 0, 0, 0, 0, &[]),
        ],
    }
}

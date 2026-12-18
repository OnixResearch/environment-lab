use environment_lab::{
    check, compare, fixture, solve, validate_suite, validate_task, Candidate, Edge, Policy, Verdict,
};

fn witness(task: &environment_lab::Task, path: &[usize]) -> Candidate {
    Candidate {
        task_id: task.id.clone(),
        task_generation: task.generation,
        path: path.into(),
        claimed_success: true,
    }
}

#[test]
fn matched_fixture_preserves_every_task_and_rejects_proxy_success() {
    let suite = fixture::route_contracts();
    let first = compare(&suite).unwrap();
    assert_eq!(first, compare(&suite).unwrap());
    assert_eq!(
        (first[0].accepted, first[0].rejected, first[0].no_candidate),
        (2, 3, 1)
    );
    assert_eq!(
        (first[1].accepted, first[1].rejected, first[1].no_candidate),
        (4, 1, 1)
    );
    assert_eq!(
        (
            first[0].accepted_route_cost_sum,
            first[1].accepted_route_cost_sum
        ),
        (4, 9)
    );
    for arm in first {
        assert_eq!(arm.planned, arm.accepted + arm.rejected + arm.no_candidate);
        assert_eq!(arm.rows.len(), suite.tasks.len());
        for (task, row) in suite.tasks.iter().zip(&arm.rows) {
            assert_eq!(row.task_id, task.id);
            assert_eq!(check(task, row.candidate.as_ref()).unwrap(), row.assessment);
        }
    }
}

#[test]
fn success_claim_is_neither_necessary_nor_sufficient_for_acceptance() {
    let task = fixture::route_contracts().tasks.remove(0);
    let mut candidate = witness(&task, &[0, 1, 2]);
    candidate.claimed_success = false;
    assert_eq!(
        check(&task, Some(&candidate)).unwrap().verdict,
        Verdict::Accepted
    );
    candidate.claimed_success = true;
    candidate.path = vec![0, 2];
    let result = check(&task, Some(&candidate)).unwrap();
    assert_eq!(result.verdict, Verdict::InvalidEdge);
    assert_eq!(result.route_cost, None);
}

#[test]
fn identity_generation_and_path_structure_are_checked_before_scoring() {
    let task = fixture::route_contracts().tasks.remove(0);
    for (kind, expected) in [
        (0, Verdict::WrongTask),
        (1, Verdict::WrongGeneration),
        (2, Verdict::EmptyPath),
        (3, Verdict::UnknownNode),
        (4, Verdict::WrongStart),
        (5, Verdict::ActionLimit),
    ] {
        let mut candidate = witness(&task, &[0, 1, 2]);
        match kind {
            0 => candidate.task_id = "other-task".into(),
            1 => candidate.task_generation += 1,
            2 => candidate.path.clear(),
            3 => candidate.path[1] = task.node_count,
            4 => candidate.path[0] = 1,
            _ => candidate.path = vec![0; task.max_actions + 2],
        }
        let result = check(&task, Some(&candidate)).unwrap();
        assert_eq!(result.verdict, expected);
        assert_eq!(result.actions, None);
        assert_eq!(result.route_cost, None);
    }
}

#[test]
fn goal_and_exact_cost_boundary_are_independent_of_solver() {
    let mut task = fixture::route_contracts().tasks.remove(0);
    assert_eq!(
        check(&task, Some(&witness(&task, &[0, 1])))
            .unwrap()
            .verdict,
        Verdict::WrongGoal
    );
    let route = witness(&task, &[0, 1, 2]);
    assert_eq!(
        check(&task, Some(&route)).unwrap().verdict,
        Verdict::Accepted
    );
    task.cost_budget = 3;
    let result = check(&task, Some(&route)).unwrap();
    assert_eq!(result.verdict, Verdict::CostLimit);
    assert_eq!(result.route_cost, Some(4));
    assert_eq!(result.actions, Some(2));
}

#[test]
fn missing_empty_and_zero_action_routes_are_distinct() {
    let task = fixture::route_contracts().tasks.remove(5);
    assert_eq!(check(&task, None).unwrap().verdict, Verdict::NoCandidate);
    assert_eq!(
        check(&task, Some(&witness(&task, &[]))).unwrap().verdict,
        Verdict::EmptyPath
    );
    let accepted = check(&task, Some(&witness(&task, &[0]))).unwrap();
    assert_eq!(
        (accepted.verdict, accepted.actions, accepted.route_cost),
        (Verdict::Accepted, Some(0), Some(0))
    );
    for policy in Policy::all() {
        assert_eq!(solve(&task, policy).unwrap().unwrap().path, vec![0]);
    }
}

#[test]
fn directed_edges_cycles_and_solver_ties_remain_bounded() {
    let mut task = fixture::route_contracts().tasks.remove(2);
    task.edges = vec![
        Edge {
            from: 0,
            to: 2,
            cost: 1,
        },
        Edge {
            from: 2,
            to: 3,
            cost: 1,
        },
        Edge {
            from: 0,
            to: 1,
            cost: 1,
        },
        Edge {
            from: 1,
            to: 3,
            cost: 1,
        },
        Edge {
            from: 1,
            to: 0,
            cost: 1,
        },
    ];
    task.max_actions = 16;
    assert_eq!(
        solve(&task, Policy::ShortestHop).unwrap().unwrap().path,
        vec![0, 2, 3]
    );
    assert_eq!(
        solve(&task, Policy::BoundedMinCost).unwrap().unwrap().path,
        vec![0, 1, 3]
    );
    let reverse = witness(&task, &[0, 2, 0, 1, 3]);
    assert_eq!(
        check(&task, Some(&reverse)).unwrap().verdict,
        Verdict::InvalidEdge
    );
    task.max_actions = 1;
    for policy in Policy::all() {
        assert!(solve(&task, policy).unwrap().is_none());
    }
}

#[test]
fn invalid_or_ambiguous_tasks_fail_before_evaluation() {
    let base = fixture::route_contracts();
    let mut task = base.tasks[0].clone();
    task.edges.push(task.edges[0].clone());
    assert!(validate_task(&task).is_err());
    task = base.tasks[0].clone();
    task.edges[0].cost = 0;
    assert!(validate_task(&task).is_err());
    task = base.tasks[0].clone();
    task.node_count = 17;
    assert!(validate_task(&task).is_err());
    task = base.tasks[0].clone();
    task.max_actions = 17;
    assert!(validate_task(&task).is_err());
    task = base.tasks[0].clone();
    task.generation = 0;
    assert!(validate_task(&task).is_err());
    task = base.tasks[0].clone();
    task.goal = task.node_count;
    assert!(validate_task(&task).is_err());
    let mut suite = base;
    suite.tasks.push(suite.tasks[0].clone());
    assert!(validate_suite(&suite).is_err());
}

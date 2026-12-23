//! Pure bounded route tasks, reference solvers and a separate result checker.
//! No processes, clocks, network, randomness, filesystem or model execution.

use std::collections::{BTreeSet, VecDeque};

pub mod chronological;
pub mod consumers;
pub mod egglog_grader;
pub mod epistemic_foraging;
pub mod epistemic_foraging_v2;
pub mod fixture;
pub mod formal_git;
pub mod json;
pub mod latent_multihop_lockbox;
pub mod lockbox_calibration;
pub mod native_repair;
pub mod noble_lineage_lockbox_v1;
pub mod noble_nssa_t2_lockbox;
pub mod noble_nssa_t3_epoch_lockbox;
pub mod noble_ssa0_lockbox;
pub mod prompt_lint;
pub mod python_algo_lockbox;
pub mod python_algo_t2_lockbox;
pub mod python_algo_t3_lockbox;
pub mod python_algo_t4_lockbox;
pub mod python_algo_tiered;
pub mod python_repo_t2_lockbox;
pub mod qualify_drvcs;
pub mod receipt;
pub mod rsi;
pub mod rwkv_walls;
pub mod sha256;
pub mod stacked_egglog_rsi_lockbox;
pub mod stacked_egglog_rsi_lockbox_v2;
pub mod stacked_egglog_rsi_lockbox_v3;
pub mod stats;
pub mod swe_serve;
pub mod tts_gen5_lockbox;
pub mod web_observation;
pub mod zero_chk_sym_lockbox;

pub const MAX_NODES: usize = 16;
pub const MAX_ACTIONS: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edge {
    pub from: usize,
    pub to: usize,
    pub cost: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    pub id: String,
    pub generation: u32,
    pub node_count: usize,
    pub start: usize,
    pub goal: usize,
    pub max_actions: usize,
    pub cost_budget: u64,
    pub edges: Vec<Edge>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suite {
    pub id: String,
    pub tasks: Vec<Task>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub task_id: String,
    pub task_generation: u32,
    /// Includes the initial node. An empty vector is not a zero-action route.
    pub path: Vec<usize>,
    /// Informational only: the checker never trusts this field.
    pub claimed_success: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Policy {
    ShortestHop,
    BoundedMinCost,
}

impl Policy {
    pub fn name(self) -> &'static str {
        match self {
            Self::ShortestHop => "shortest-hop",
            Self::BoundedMinCost => "bounded-min-cost",
        }
    }

    pub fn all() -> [Self; 2] {
        [Self::ShortestHop, Self::BoundedMinCost]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Accepted,
    NoCandidate,
    WrongTask,
    WrongGeneration,
    EmptyPath,
    ActionLimit,
    UnknownNode,
    WrongStart,
    InvalidEdge,
    WrongGoal,
    CostLimit,
}

impl Verdict {
    pub fn name(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::NoCandidate => "no-candidate",
            Self::WrongTask => "rejected-task-identity",
            Self::WrongGeneration => "rejected-generation",
            Self::EmptyPath => "rejected-empty-path",
            Self::ActionLimit => "rejected-action-limit",
            Self::UnknownNode => "rejected-unknown-node",
            Self::WrongStart => "rejected-start",
            Self::InvalidEdge => "rejected-edge",
            Self::WrongGoal => "rejected-goal",
            Self::CostLimit => "rejected-cost-limit",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assessment {
    pub verdict: Verdict,
    /// Available after identity, path-length, node and start validation.
    pub actions: Option<usize>,
    /// Available only after every directed edge was verified.
    pub route_cost: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskResult {
    pub task_id: String,
    pub candidate: Option<Candidate>,
    pub assessment: Assessment,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArmResult {
    pub policy: Policy,
    pub planned: usize,
    pub accepted: usize,
    pub rejected: usize,
    pub no_candidate: usize,
    pub accepted_route_cost_sum: u64,
    pub rows: Vec<TaskResult>,
}

fn valid_id(value: &str) -> bool {
    (1..=64).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

pub fn validate_task(task: &Task) -> Result<(), String> {
    if !valid_id(&task.id) || task.generation == 0 {
        return Err(
            "task ID must be 1..=64 safe ASCII characters; generation must be positive".into(),
        );
    }
    if !(1..=MAX_NODES).contains(&task.node_count)
        || task.start >= task.node_count
        || task.goal >= task.node_count
        || task.max_actions > MAX_ACTIONS
        || task.cost_budget > 16_000
        || task.edges.len() > 64
    {
        return Err("task node, action, cost or edge bounds are invalid".into());
    }
    let mut pairs = BTreeSet::new();
    for edge in &task.edges {
        if edge.from >= task.node_count
            || edge.to >= task.node_count
            || !(1..=1000).contains(&edge.cost)
            || !pairs.insert((edge.from, edge.to))
        {
            return Err("edges need valid nodes, cost 1..=1000 and unique directed pairs".into());
        }
    }
    Ok(())
}

pub fn validate_suite(suite: &Suite) -> Result<(), String> {
    if !valid_id(&suite.id) || !(1..=64).contains(&suite.tasks.len()) {
        return Err("suite needs a bounded ID and 1..=64 tasks".into());
    }
    let mut ids = BTreeSet::new();
    for task in &suite.tasks {
        validate_task(task)?;
        if !ids.insert(&task.id) {
            return Err("task IDs must be unique within the suite".into());
        }
    }
    Ok(())
}

/// Validate a candidate independently of its producer or success claim.
/// This is a separate code path, not process isolation or formal verification.
pub fn check(task: &Task, candidate: Option<&Candidate>) -> Result<Assessment, String> {
    validate_task(task)?;
    let reject = |verdict| Assessment {
        verdict,
        actions: None,
        route_cost: None,
    };
    let Some(candidate) = candidate else {
        return Ok(reject(Verdict::NoCandidate));
    };
    if candidate.task_id != task.id {
        return Ok(reject(Verdict::WrongTask));
    }
    if candidate.task_generation != task.generation {
        return Ok(reject(Verdict::WrongGeneration));
    }
    if candidate.path.is_empty() {
        return Ok(reject(Verdict::EmptyPath));
    }
    // Bound before traversing an externally supplied path.
    if candidate.path.len() - 1 > task.max_actions {
        return Ok(reject(Verdict::ActionLimit));
    }
    if candidate.path.iter().any(|&node| node >= task.node_count) {
        return Ok(reject(Verdict::UnknownNode));
    }
    if candidate.path[0] != task.start {
        return Ok(reject(Verdict::WrongStart));
    }
    let actions = Some(candidate.path.len() - 1);
    let mut route_cost = 0;
    for pair in candidate.path.windows(2) {
        let Some(edge) = task
            .edges
            .iter()
            .find(|edge| edge.from == pair[0] && edge.to == pair[1])
        else {
            return Ok(Assessment {
                verdict: Verdict::InvalidEdge,
                actions,
                route_cost: None,
            });
        };
        route_cost += edge.cost;
    }
    let verdict = if candidate.path.last() != Some(&task.goal) {
        Verdict::WrongGoal
    } else if route_cost > task.cost_budget {
        Verdict::CostLimit
    } else {
        Verdict::Accepted
    };
    Ok(Assessment {
        verdict,
        actions,
        route_cost: Some(route_cost),
    })
}

fn shortest_hop(task: &Task) -> Option<Vec<usize>> {
    let mut visited = vec![false; task.node_count];
    let mut queue = VecDeque::from([vec![task.start]]);
    visited[task.start] = true;
    while let Some(path) = queue.pop_front() {
        let node = *path.last().expect("nonempty solver path");
        if node == task.goal {
            return Some(path);
        }
        if path.len() - 1 == task.max_actions {
            continue;
        }
        for edge in task.edges.iter().filter(|edge| edge.from == node) {
            if !visited[edge.to] {
                visited[edge.to] = true;
                let mut next = path.clone();
                next.push(edge.to);
                queue.push_back(next);
            }
        }
    }
    None
}

fn bounded_min_cost(task: &Task) -> Option<Vec<usize>> {
    // Each layer represents exactly k actions. Keep one least-cost label per
    // (layer,node); tie-break on the complete node sequence, independent of edges.
    let mut layer: Vec<Option<(u64, Vec<usize>)>> = vec![None; task.node_count];
    layer[task.start] = Some((0, vec![task.start]));
    let mut best: Option<(u64, Vec<usize>)> = None;
    for actions in 0..=task.max_actions {
        if let Some(goal) = &layer[task.goal] {
            if best
                .as_ref()
                .is_none_or(|old| (goal.0, goal.1.len(), &goal.1) < (old.0, old.1.len(), &old.1))
            {
                best = Some(goal.clone());
            }
        }
        if actions == task.max_actions {
            break;
        }
        let mut next: Vec<Option<(u64, Vec<usize>)>> = vec![None; task.node_count];
        for edge in &task.edges {
            if let Some((cost, path)) = &layer[edge.from] {
                let mut next_path = path.clone();
                next_path.push(edge.to);
                let proposal = (cost + edge.cost, next_path);
                if next[edge.to].as_ref().is_none_or(|old| proposal < *old) {
                    next[edge.to] = Some(proposal);
                }
            }
        }
        layer = next;
    }
    best.map(|(_, path)| path)
}

/// Both reference policies observe the entire public task and emit at most one
/// route. Their search bounds are finite; no equal wall-clock budget is claimed.
pub fn solve(task: &Task, policy: Policy) -> Result<Option<Candidate>, String> {
    validate_task(task)?;
    let path = match policy {
        Policy::ShortestHop => shortest_hop(task),
        Policy::BoundedMinCost => bounded_min_cost(task),
    };
    Ok(path.map(|path| Candidate {
        task_id: task.id.clone(),
        task_generation: task.generation,
        path,
        claimed_success: true,
    }))
}

pub fn compare(suite: &Suite) -> Result<Vec<ArmResult>, String> {
    validate_suite(suite)?;
    Policy::all()
        .into_iter()
        .map(|policy| {
            let mut result = ArmResult {
                policy,
                planned: suite.tasks.len(),
                accepted: 0,
                rejected: 0,
                no_candidate: 0,
                accepted_route_cost_sum: 0,
                rows: Vec::new(),
            };
            for task in &suite.tasks {
                let candidate = solve(task, policy)?;
                let assessment = check(task, candidate.as_ref())?;
                match assessment.verdict {
                    Verdict::Accepted => {
                        result.accepted += 1;
                        result.accepted_route_cost_sum +=
                            assessment.route_cost.expect("accepted cost");
                    }
                    Verdict::NoCandidate => result.no_candidate += 1,
                    _ => result.rejected += 1,
                }
                result.rows.push(TaskResult {
                    task_id: task.id.clone(),
                    candidate,
                    assessment,
                });
            }
            Ok(result)
        })
        .collect()
}

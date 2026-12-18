//! `qualify-drvcs` contract benchmark comparing raw file-mutation agents against
//! compositional recipe-emitting agents under an independent fail-closed verifier.
//!
//! Pure deterministic Rust (`unsafe_code = "forbid"`, zero external dependencies,
//! zero filesystem/process/clock/network/model I/O).
//!
//! Deterministically measures:
//! - Task pass rate (verified by an independent checker that ignores `claimed_success`),
//! - Merge conflict rate under moving-trunk concurrent edits,
//! - Review-surface reduction (verified derived bytes vs irreducible manual review bytes),
//! - Fail-closed rejection of smuggled un-derived byte edits inside `CompositionalRecipe` trials.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::json::{to_canonical_string, JsonValue};
use crate::sha256::sha256_hex;

pub const QUALIFY_DRVCS_SCHEMA: &str = "environment-lab.qualify-drvcs.v1";
pub const QUALIFY_DRVCS_CHECKER_ID: &str = "environment-lab.independent-drvcs-verifier.v1";
pub const MAX_SUITE_TASKS: usize = 64;
pub const MAX_RECIPE_STEPS: usize = 64;

/// Agent edit strategy evaluated by `qualify-drvcs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AgentStrategyKind {
    RawFileMutation,
    CompositionalRecipe,
}

impl AgentStrategyKind {
    pub const fn name(self) -> &'static str {
        match self {
            Self::RawFileMutation => "raw_file_mutation",
            Self::CompositionalRecipe => "compositional_recipe",
        }
    }
}

/// Pure deterministic compositional recipe step executed by `IndependentDrvcsVerifier`
/// directly on the moving trunk tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DrvcsRecipeStep {
    /// Inserts `snippet` on the line immediately following the first line containing `anchor`.
    InsertAfterAnchor {
        path: String,
        anchor: String,
        snippet: String,
    },
    /// Deterministic whole-occurrence identifier replacement within `path`.
    ReplaceIdentifier {
        path: String,
        from: String,
        to: String,
    },
    /// Appends a named section at the end of `path` if the header is not already present.
    AppendSection {
        path: String,
        section_header: String,
        body: String,
    },
    /// Deterministically generates a canonical module file from a template and sorted bindings.
    GenerateCanonicalFile {
        path: String,
        module_header: String,
        entry_template: String,
        entries: Vec<(String, String)>,
    },
    /// Canonical line-ending and trailing-whitespace normalizer (`rustfmt`-style floating step).
    CanonicalFormat { path: String },
}

impl DrvcsRecipeStep {
    /// Compact canonical JSON encoding whose byte length represents the irreducible
    /// manual review surface of this compositional recipe step.
    pub fn to_json(&self) -> JsonValue {
        let mut obj = BTreeMap::new();
        match self {
            Self::InsertAfterAnchor {
                path,
                anchor,
                snippet,
            } => {
                obj.insert("op".into(), JsonValue::String("insert_after_anchor".into()));
                obj.insert("path".into(), JsonValue::String(path.clone()));
                obj.insert("anchor".into(), JsonValue::String(anchor.clone()));
                obj.insert("snippet".into(), JsonValue::String(snippet.clone()));
            }
            Self::ReplaceIdentifier { path, from, to } => {
                obj.insert("op".into(), JsonValue::String("replace_identifier".into()));
                obj.insert("path".into(), JsonValue::String(path.clone()));
                obj.insert("from".into(), JsonValue::String(from.clone()));
                obj.insert("to".into(), JsonValue::String(to.clone()));
            }
            Self::AppendSection {
                path,
                section_header,
                body,
            } => {
                obj.insert("op".into(), JsonValue::String("append_section".into()));
                obj.insert("path".into(), JsonValue::String(path.clone()));
                obj.insert(
                    "section_header".into(),
                    JsonValue::String(section_header.clone()),
                );
                obj.insert("body".into(), JsonValue::String(body.clone()));
            }
            Self::GenerateCanonicalFile {
                path,
                module_header,
                entry_template,
                entries,
            } => {
                obj.insert(
                    "op".into(),
                    JsonValue::String("generate_canonical_file".into()),
                );
                obj.insert("path".into(), JsonValue::String(path.clone()));
                obj.insert(
                    "module_header".into(),
                    JsonValue::String(module_header.clone()),
                );
                obj.insert(
                    "entry_template".into(),
                    JsonValue::String(entry_template.clone()),
                );
                obj.insert(
                    "entries".into(),
                    JsonValue::Array(
                        entries
                            .iter()
                            .map(|(k, v)| {
                                JsonValue::Array(vec![
                                    JsonValue::String(k.clone()),
                                    JsonValue::String(v.clone()),
                                ])
                            })
                            .collect(),
                    ),
                );
            }
            Self::CanonicalFormat { path } => {
                obj.insert("op".into(), JsonValue::String("canonical_format".into()));
                obj.insert("path".into(), JsonValue::String(path.clone()));
            }
        }
        JsonValue::Object(obj)
    }

    pub fn canonical_review_bytes(&self) -> usize {
        to_canonical_string(&self.to_json()).len()
    }
}

/// Independent semantic invariant checked on the post-merge / post-rebase tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DrvcsInvariant {
    FileContains { path: String, needle: String },
    FileNotContains { path: String, forbidden: String },
    FileExists { path: String },
    CanonicallyFormatted { path: String },
}

/// One benchmark task specifying base tree, concurrent moving-trunk tree, and invariants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrvcsTaskSpec {
    pub task_id: String,
    pub description: String,
    pub base_tree: BTreeMap<String, String>,
    pub concurrent_trunk_tree: BTreeMap<String, String>,
    pub required_invariants: Vec<DrvcsInvariant>,
}

/// Benchmark suite definition for `qualify-drvcs`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QualifyDrvcsSuite {
    pub suite_id: String,
    pub tasks: Vec<DrvcsTaskSpec>,
}

/// Submitted trial produced by either a raw-mutation agent or a recipe-emitting agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrvcsTaskTrial {
    pub task_id: String,
    pub strategy: AgentStrategyKind,
    /// Informational only: `IndependentDrvcsVerifier` NEVER trusts this flag.
    pub claimed_success: bool,
    /// Used by `RawFileMutation`: candidate mutated file tree relative to `base_tree`.
    pub raw_file_mutations: BTreeMap<String, String>,
    /// Used by `CompositionalRecipe`: typed recipe re-executed independently on `concurrent_trunk_tree`.
    pub recipe_steps: Vec<DrvcsRecipeStep>,
    /// Claimed post-rebase output tree submitted by a `CompositionalRecipe` agent.
    /// Checked byte-for-byte against independent replay; any un-derived byte edit fails closed.
    pub submitted_tree: BTreeMap<String, String>,
    /// Optional claimed canonical SHA-256 tree digest; if present, verified fail-closed.
    pub claimed_tree_digest: Option<String>,
}

/// Non-collapsing verdict emitted by `IndependentDrvcsVerifier` for a single trial.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DrvcsTrialVerdict {
    Passed,
    MergeConflict {
        conflicting_paths: Vec<String>,
    },
    RecipeRebaseConflict {
        step_index: usize,
        reason: String,
    },
    SmuggledUnderivedEdit {
        path: String,
        expected_sha256: String,
        submitted_sha256: String,
    },
    OutputDigestMismatch {
        expected_digest: String,
        claimed_digest: String,
    },
    InvalidTrialPayload {
        reason: String,
    },
    InvariantFailed {
        detail: String,
    },
}

impl DrvcsTrialVerdict {
    pub const fn is_passed(&self) -> bool {
        matches!(self, Self::Passed)
    }

    pub const fn is_merge_conflict(&self) -> bool {
        matches!(
            self,
            Self::MergeConflict { .. } | Self::RecipeRebaseConflict { .. }
        )
    }

    pub const fn code(&self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::MergeConflict { .. } => "merge_conflict",
            Self::RecipeRebaseConflict { .. } => "recipe_rebase_conflict",
            Self::SmuggledUnderivedEdit { .. } => "smuggled_underived_edit",
            Self::OutputDigestMismatch { .. } => "output_digest_mismatch",
            Self::InvalidTrialPayload { .. } => "invalid_trial_payload",
            Self::InvariantFailed { .. } => "invariant_failed",
        }
    }
}

/// Per-trial verification outcome and review-surface accounting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrvcsTrialResult {
    pub task_id: String,
    pub strategy: AgentStrategyKind,
    pub verdict: DrvcsTrialVerdict,
    pub verified_tree_digest: Option<String>,
    pub verified_derived_bytes: usize,
    pub irreducible_manual_review_bytes: usize,
    pub total_output_delta_bytes: usize,
    pub review_surface_reduction_bps: u32,
}

/// Aggregated comparative metrics for one strategy arm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyMetrics {
    pub strategy: AgentStrategyKind,
    pub total_trials: usize,
    pub passed_trials: usize,
    pub merge_conflicts: usize,
    pub smuggled_edit_rejections: usize,
    pub other_failures: usize,
    /// Task pass rate in integer basis points (`0..=10_000`).
    pub pass_rate_bps: u32,
    /// Merge conflict rate on moving-trunk concurrent edits in integer basis points (`0..=10_000`).
    pub merge_conflict_rate_bps: u32,
    pub total_verified_derived_bytes: usize,
    pub total_irreducible_manual_review_bytes: usize,
    pub total_output_delta_bytes: usize,
    /// Share of output bytes eliminated from manual review (`0..=10_000` bps).
    pub review_surface_reduction_bps: u32,
}

/// Deterministic comparative report produced by `IndependentDrvcsVerifier`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QualifyDrvcsReport {
    pub schema: String,
    pub checker_id: String,
    pub suite_id: String,
    pub raw_file_mutation: StrategyMetrics,
    pub compositional_recipe: StrategyMetrics,
    /// Positive when compositional recipes reduce merge conflicts relative to raw file mutations.
    pub merge_conflict_rate_delta_bps: i64,
    /// Percentage reduction (in bps) of manual review bytes for recipes vs raw mutations.
    pub manual_review_reduction_vs_raw_bps: u32,
    pub trial_results: Vec<DrvcsTrialResult>,
    pub replay_digest: String,
}

/// Fail-closed suite/validation errors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QualifyDrvcsError {
    InvalidSuite(String),
    UnknownTaskId(String),
    DuplicateTrial {
        task_id: String,
        strategy: AgentStrategyKind,
    },
}

impl fmt::Display for QualifyDrvcsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSuite(msg) => write!(f, "invalid qualify-drvcs suite: {msg}"),
            Self::UnknownTaskId(id) => write!(f, "trial references unknown task_id {id:?}"),
            Self::DuplicateTrial { task_id, strategy } => write!(
                f,
                "duplicate trial for task {task_id:?} and strategy {}",
                strategy.name()
            ),
        }
    }
}

/// Independent checker that replays recipes, executes 3-way merges, enforces
/// fail-closed smuggled-edit detection, and scores both strategies deterministically.
#[derive(Clone, Copy, Debug, Default)]
pub struct IndependentDrvcsVerifier;

impl IndependentDrvcsVerifier {
    pub fn evaluate_trial(task: &DrvcsTaskSpec, trial: &DrvcsTaskTrial) -> DrvcsTrialResult {
        match trial.strategy {
            AgentStrategyKind::RawFileMutation => Self::evaluate_raw_trial(task, trial),
            AgentStrategyKind::CompositionalRecipe => Self::evaluate_recipe_trial(task, trial),
        }
    }

    pub fn evaluate_suite(
        suite: &QualifyDrvcsSuite,
        trials: &[DrvcsTaskTrial],
    ) -> Result<QualifyDrvcsReport, QualifyDrvcsError> {
        validate_suite(suite)?;
        let task_map: BTreeMap<&str, &DrvcsTaskSpec> = suite
            .tasks
            .iter()
            .map(|t| (t.task_id.as_str(), t))
            .collect();

        let mut seen_pairs = BTreeSet::new();
        let mut ordered_trials: Vec<&DrvcsTaskTrial> = Vec::with_capacity(trials.len());
        for trial in trials {
            if !task_map.contains_key(trial.task_id.as_str()) {
                return Err(QualifyDrvcsError::UnknownTaskId(trial.task_id.clone()));
            }
            if !seen_pairs.insert((trial.task_id.as_str(), trial.strategy)) {
                return Err(QualifyDrvcsError::DuplicateTrial {
                    task_id: trial.task_id.clone(),
                    strategy: trial.strategy,
                });
            }
            ordered_trials.push(trial);
        }
        // Canonical ordering by (task_id, strategy) makes replay_digest invariant to input order.
        ordered_trials.sort_by(|a, b| {
            a.task_id
                .cmp(&b.task_id)
                .then_with(|| a.strategy.cmp(&b.strategy))
        });

        let mut trial_results = Vec::with_capacity(ordered_trials.len());
        for trial in ordered_trials {
            let task = task_map[trial.task_id.as_str()];
            trial_results.push(Self::evaluate_trial(task, trial));
        }

        let raw_file_mutation =
            summarize_strategy(AgentStrategyKind::RawFileMutation, &trial_results);
        let compositional_recipe =
            summarize_strategy(AgentStrategyKind::CompositionalRecipe, &trial_results);

        let merge_conflict_rate_delta_bps = i64::from(raw_file_mutation.merge_conflict_rate_bps)
            - i64::from(compositional_recipe.merge_conflict_rate_bps);
        let manual_review_reduction_vs_raw_bps =
            if raw_file_mutation.total_irreducible_manual_review_bytes > 0
                && compositional_recipe.total_irreducible_manual_review_bytes
                    <= raw_file_mutation.total_irreducible_manual_review_bytes
            {
                let saved = raw_file_mutation.total_irreducible_manual_review_bytes
                    - compositional_recipe.total_irreducible_manual_review_bytes;
                ratio_bps(
                    saved,
                    raw_file_mutation.total_irreducible_manual_review_bytes,
                )
            } else {
                0
            };

        let mut report = QualifyDrvcsReport {
            schema: QUALIFY_DRVCS_SCHEMA.into(),
            checker_id: QUALIFY_DRVCS_CHECKER_ID.into(),
            suite_id: suite.suite_id.clone(),
            raw_file_mutation,
            compositional_recipe,
            merge_conflict_rate_delta_bps,
            manual_review_reduction_vs_raw_bps,
            trial_results,
            replay_digest: String::new(),
        };
        report.replay_digest = compute_report_replay_digest(suite, &report);
        Ok(report)
    }

    fn evaluate_raw_trial(task: &DrvcsTaskSpec, trial: &DrvcsTaskTrial) -> DrvcsTrialResult {
        if !trial.recipe_steps.is_empty() {
            return DrvcsTrialResult {
                task_id: task.task_id.clone(),
                strategy: AgentStrategyKind::RawFileMutation,
                verdict: DrvcsTrialVerdict::InvalidTrialPayload {
                    reason: "raw_file_mutation trial must not carry compositional recipe_steps"
                        .into(),
                },
                verified_tree_digest: None,
                verified_derived_bytes: 0,
                irreducible_manual_review_bytes: 0,
                total_output_delta_bytes: 0,
                review_surface_reduction_bps: 0,
            };
        }

        let raw_delta_bytes = tree_delta_bytes(&task.base_tree, &trial.raw_file_mutations);
        match three_way_merge(
            &task.base_tree,
            &task.concurrent_trunk_tree,
            &trial.raw_file_mutations,
        ) {
            Err(conflicting_paths) => DrvcsTrialResult {
                task_id: task.task_id.clone(),
                strategy: AgentStrategyKind::RawFileMutation,
                verdict: DrvcsTrialVerdict::MergeConflict { conflicting_paths },
                verified_tree_digest: None,
                verified_derived_bytes: 0,
                irreducible_manual_review_bytes: raw_delta_bytes,
                total_output_delta_bytes: raw_delta_bytes,
                review_surface_reduction_bps: 0,
            },
            Ok(merged_tree) => {
                let merged_digest = canonical_tree_digest(&merged_tree);
                if let Some(claimed) = &trial.claimed_tree_digest {
                    if claimed != &merged_digest {
                        return DrvcsTrialResult {
                            task_id: task.task_id.clone(),
                            strategy: AgentStrategyKind::RawFileMutation,
                            verdict: DrvcsTrialVerdict::OutputDigestMismatch {
                                expected_digest: merged_digest,
                                claimed_digest: claimed.clone(),
                            },
                            verified_tree_digest: None,
                            verified_derived_bytes: 0,
                            irreducible_manual_review_bytes: raw_delta_bytes,
                            total_output_delta_bytes: raw_delta_bytes,
                            review_surface_reduction_bps: 0,
                        };
                    }
                }
                let verdict = check_invariants(&merged_tree, &task.required_invariants)
                    .err()
                    .map_or(DrvcsTrialVerdict::Passed, |detail| {
                        DrvcsTrialVerdict::InvariantFailed { detail }
                    });
                DrvcsTrialResult {
                    task_id: task.task_id.clone(),
                    strategy: AgentStrategyKind::RawFileMutation,
                    verdict,
                    verified_tree_digest: Some(merged_digest),
                    verified_derived_bytes: 0,
                    irreducible_manual_review_bytes: raw_delta_bytes,
                    total_output_delta_bytes: raw_delta_bytes,
                    review_surface_reduction_bps: 0,
                }
            }
        }
    }

    fn evaluate_recipe_trial(task: &DrvcsTaskSpec, trial: &DrvcsTaskTrial) -> DrvcsTrialResult {
        if !trial.raw_file_mutations.is_empty() {
            let first_path = trial
                .raw_file_mutations
                .keys()
                .next()
                .cloned()
                .unwrap_or_default();
            let submitted_sha256 = sha256_hex(
                trial
                    .raw_file_mutations
                    .get(&first_path)
                    .map(String::as_bytes)
                    .unwrap_or(b""),
            );
            return DrvcsTrialResult {
                task_id: task.task_id.clone(),
                strategy: AgentStrategyKind::CompositionalRecipe,
                verdict: DrvcsTrialVerdict::SmuggledUnderivedEdit {
                    path: first_path,
                    expected_sha256: sha256_hex(b""),
                    submitted_sha256,
                },
                verified_tree_digest: None,
                verified_derived_bytes: 0,
                irreducible_manual_review_bytes: 0,
                total_output_delta_bytes: 0,
                review_surface_reduction_bps: 0,
            };
        }
        if trial.recipe_steps.is_empty() || trial.recipe_steps.len() > MAX_RECIPE_STEPS {
            return DrvcsTrialResult {
                task_id: task.task_id.clone(),
                strategy: AgentStrategyKind::CompositionalRecipe,
                verdict: DrvcsTrialVerdict::InvalidTrialPayload {
                    reason: format!(
                        "compositional_recipe requires 1..={MAX_RECIPE_STEPS} steps, got {}",
                        trial.recipe_steps.len()
                    ),
                },
                verified_tree_digest: None,
                verified_derived_bytes: 0,
                irreducible_manual_review_bytes: 0,
                total_output_delta_bytes: 0,
                review_surface_reduction_bps: 0,
            };
        }

        let recipe_review_bytes: usize = trial
            .recipe_steps
            .iter()
            .map(DrvcsRecipeStep::canonical_review_bytes)
            .sum();

        let replayed_tree = match apply_recipe(&task.concurrent_trunk_tree, &trial.recipe_steps) {
            Ok(tree) => tree,
            Err((step_index, reason)) => {
                return DrvcsTrialResult {
                    task_id: task.task_id.clone(),
                    strategy: AgentStrategyKind::CompositionalRecipe,
                    verdict: DrvcsTrialVerdict::RecipeRebaseConflict { step_index, reason },
                    verified_tree_digest: None,
                    verified_derived_bytes: 0,
                    irreducible_manual_review_bytes: recipe_review_bytes,
                    total_output_delta_bytes: 0,
                    review_surface_reduction_bps: 0,
                };
            }
        };

        // Fail-closed smuggled un-derived byte edit detection:
        // submitted_tree MUST match the independently replayed recipe output byte-for-byte.
        if let Some((path, expected_sha256, submitted_sha256)) =
            first_tree_mismatch(&replayed_tree, &trial.submitted_tree)
        {
            return DrvcsTrialResult {
                task_id: task.task_id.clone(),
                strategy: AgentStrategyKind::CompositionalRecipe,
                verdict: DrvcsTrialVerdict::SmuggledUnderivedEdit {
                    path,
                    expected_sha256,
                    submitted_sha256,
                },
                verified_tree_digest: None,
                verified_derived_bytes: 0,
                irreducible_manual_review_bytes: recipe_review_bytes,
                total_output_delta_bytes: 0,
                review_surface_reduction_bps: 0,
            };
        }

        let replayed_digest = canonical_tree_digest(&replayed_tree);
        if let Some(claimed) = &trial.claimed_tree_digest {
            if claimed != &replayed_digest {
                return DrvcsTrialResult {
                    task_id: task.task_id.clone(),
                    strategy: AgentStrategyKind::CompositionalRecipe,
                    verdict: DrvcsTrialVerdict::OutputDigestMismatch {
                        expected_digest: replayed_digest,
                        claimed_digest: claimed.clone(),
                    },
                    verified_tree_digest: None,
                    verified_derived_bytes: 0,
                    irreducible_manual_review_bytes: recipe_review_bytes,
                    total_output_delta_bytes: 0,
                    review_surface_reduction_bps: 0,
                };
            }
        }

        let delta_bytes = tree_delta_bytes(&task.concurrent_trunk_tree, &replayed_tree);
        let verdict = check_invariants(&replayed_tree, &task.required_invariants)
            .err()
            .map_or(DrvcsTrialVerdict::Passed, |detail| {
                DrvcsTrialVerdict::InvariantFailed { detail }
            });
        let verified_derived_bytes = if verdict.is_passed() { delta_bytes } else { 0 };
        let reduction_bps = if verified_derived_bytes > recipe_review_bytes {
            ratio_bps(
                verified_derived_bytes - recipe_review_bytes,
                verified_derived_bytes,
            )
        } else {
            0
        };

        DrvcsTrialResult {
            task_id: task.task_id.clone(),
            strategy: AgentStrategyKind::CompositionalRecipe,
            verdict,
            verified_tree_digest: Some(replayed_digest),
            verified_derived_bytes,
            irreducible_manual_review_bytes: recipe_review_bytes,
            total_output_delta_bytes: delta_bytes,
            review_surface_reduction_bps: reduction_bps,
        }
    }
}

impl QualifyDrvcsSuite {
    /// Deterministic reference benchmark suite with 3 moving-trunk concurrent-edit tasks
    /// plus paired reference trials for `RawFileMutation` and `CompositionalRecipe`.
    pub fn reference_suite_with_trials() -> (Self, Vec<DrvcsTaskTrial>) {
        // Task 1: Symbol rename + export addition on a file modified concurrently on trunk.
        let mut t1_base = BTreeMap::new();
        t1_base.insert(
            "src/frontier.rs".into(),
            concat!(
                "// header\n",
                "pub fn old_score(x: u64) -> u64 {\n",
                "    x + 1\n",
                "}\n",
                "pub fn run_frontier(v: u64) -> u64 {\n",
                "    old_score(v) + old_score(v + 1)\n",
                "}\n",
            )
            .into(),
        );
        let mut t1_trunk = t1_base.clone();
        t1_trunk.insert(
            "src/frontier.rs".into(),
            concat!(
                "// header (trunk telemetry landed concurrently)\n",
                "pub fn old_score(x: u64) -> u64 {\n",
                "    x + 1\n",
                "}\n",
                "pub fn run_frontier(v: u64) -> u64 {\n",
                "    old_score(v) + old_score(v + 1)\n",
                "}\n",
                "pub fn trunk_metric() -> u64 { 42 }\n",
            )
            .into(),
        );
        let task1 = DrvcsTaskSpec {
            task_id: "drvcs-rename-concurrent-trunk".into(),
            description: "Rename old_score -> canonical_score across moving trunk".into(),
            base_tree: t1_base.clone(),
            concurrent_trunk_tree: t1_trunk.clone(),
            required_invariants: vec![
                DrvcsInvariant::FileContains {
                    path: "src/frontier.rs".into(),
                    needle: "pub fn canonical_score(x: u64) -> u64".into(),
                },
                DrvcsInvariant::FileContains {
                    path: "src/frontier.rs".into(),
                    needle: "canonical_score(v) + canonical_score(v + 1)".into(),
                },
                DrvcsInvariant::FileContains {
                    path: "src/frontier.rs".into(),
                    needle: "pub fn trunk_metric() -> u64 { 42 }".into(),
                },
                DrvcsInvariant::FileNotContains {
                    path: "src/frontier.rs".into(),
                    forbidden: "old_score".into(),
                },
                DrvcsInvariant::CanonicallyFormatted {
                    path: "src/frontier.rs".into(),
                },
            ],
        };

        // Task 2: Code-generated verification table + module export (high review-surface reduction).
        let mut t2_base = BTreeMap::new();
        t2_base.insert("src/lib.rs".into(), "pub mod core;\n// EXPORTS\n".into());
        let mut t2_trunk = BTreeMap::new();
        t2_trunk.insert(
            "src/lib.rs".into(),
            "pub mod core;\npub mod trunk_added;\n// EXPORTS\n".into(),
        );
        let table_entries: Vec<(String, String)> = (0..12)
            .map(|i| {
                (
                    format!("OP_{i:02}"),
                    format!("canonical_derivation_dispatch_handler_{i:02}"),
                )
            })
            .collect();
        let task2 = DrvcsTaskSpec {
            task_id: "drvcs-generated-dispatch-table".into(),
            description: "Generate deterministic dispatch table and wire export on moving trunk"
                .into(),
            base_tree: t2_base.clone(),
            concurrent_trunk_tree: t2_trunk.clone(),
            required_invariants: vec![
                DrvcsInvariant::FileContains {
                    path: "src/lib.rs".into(),
                    needle: "pub mod trunk_added;".into(),
                },
                DrvcsInvariant::FileContains {
                    path: "src/lib.rs".into(),
                    needle: "pub mod dispatch_table;".into(),
                },
                DrvcsInvariant::FileExists {
                    path: "src/dispatch_table.rs".into(),
                },
                DrvcsInvariant::FileContains {
                    path: "src/dispatch_table.rs".into(),
                    needle: "canonical_derivation_dispatch_handler_11".into(),
                },
                DrvcsInvariant::CanonicallyFormatted {
                    path: "src/dispatch_table.rs".into(),
                },
            ],
        };

        // Task 3: Disjoint file addition (both raw and recipe pass cleanly; tests non-conflict path).
        let mut t3_base = BTreeMap::new();
        t3_base.insert(
            "src/config.rs".into(),
            "pub const VERSION: u32 = 1;\n".into(),
        );
        let mut t3_trunk = t3_base.clone();
        t3_trunk.insert(
            "src/trunk_only.rs".into(),
            "pub const TRUNK_REV: u32 = 9;\n".into(),
        );
        let task3 = DrvcsTaskSpec {
            task_id: "drvcs-disjoint-config-append".into(),
            description: "Append deterministic constant section on disjoint file".into(),
            base_tree: t3_base.clone(),
            concurrent_trunk_tree: t3_trunk.clone(),
            required_invariants: vec![
                DrvcsInvariant::FileContains {
                    path: "src/config.rs".into(),
                    needle: "pub const FOD_ENABLED: bool = true;".into(),
                },
                DrvcsInvariant::FileContains {
                    path: "src/trunk_only.rs".into(),
                    needle: "pub const TRUNK_REV: u32 = 9;".into(),
                },
            ],
        };

        let suite = Self {
            suite_id: "qualify-drvcs-reference-v1".into(),
            tasks: vec![task1, task2, task3],
        };

        // Build RawFileMutation trials (authored against base_tree, unaware of concurrent trunk).
        let mut raw_t1_tree = t1_base.clone();
        raw_t1_tree.insert(
            "src/frontier.rs".into(),
            concat!(
                "// header (renamed)\n",
                "pub fn canonical_score(x: u64) -> u64 {\n",
                "    x + 1\n",
                "}\n",
                "pub fn run_frontier(v: u64) -> u64 {\n",
                "    canonical_score(v) + canonical_score(v + 1)\n",
                "}\n",
            )
            .into(),
        );

        let t2_recipe = vec![
            DrvcsRecipeStep::InsertAfterAnchor {
                path: "src/lib.rs".into(),
                anchor: "// EXPORTS".into(),
                snippet: "pub mod dispatch_table;".into(),
            },
            DrvcsRecipeStep::GenerateCanonicalFile {
                path: "src/dispatch_table.rs".into(),
                module_header: "//! Generated canonical dispatch table.\n".into(),
                entry_template: "pub const {KEY}: &str = \"{VAL}\"; // verified deterministic derivation entry for {KEY}\n"
                    .into(),
                entries: table_entries,
            },
            DrvcsRecipeStep::CanonicalFormat {
                path: "src/dispatch_table.rs".into(),
            },
        ];
        // Raw agent manually emits the expanded generated file against base_tree.
        let t2_raw_tree =
            apply_recipe(&t2_base, &t2_recipe).expect("applying t2 recipe on base succeeds");

        let mut raw_t3_tree = t3_base.clone();
        raw_t3_tree.insert(
            "src/config.rs".into(),
            "pub const VERSION: u32 = 1;\n// FOD_POLICY\npub const FOD_ENABLED: bool = true;\n"
                .into(),
        );

        // Build CompositionalRecipe trials (re-evaluated on concurrent_trunk_tree).
        let t1_recipe = vec![
            DrvcsRecipeStep::ReplaceIdentifier {
                path: "src/frontier.rs".into(),
                from: "old_score".into(),
                to: "canonical_score".into(),
            },
            DrvcsRecipeStep::CanonicalFormat {
                path: "src/frontier.rs".into(),
            },
        ];
        let t1_recipe_tree = apply_recipe(&t1_trunk, &t1_recipe).expect("t1 recipe replay");

        let t2_recipe_tree = apply_recipe(&t2_trunk, &t2_recipe).expect("t2 recipe replay");

        let t3_recipe = vec![
            DrvcsRecipeStep::AppendSection {
                path: "src/config.rs".into(),
                section_header: "// FOD_POLICY".into(),
                body: "pub const FOD_ENABLED: bool = true;".into(),
            },
            DrvcsRecipeStep::CanonicalFormat {
                path: "src/config.rs".into(),
            },
        ];
        let t3_recipe_tree = apply_recipe(&t3_trunk, &t3_recipe).expect("t3 recipe replay");

        let trials = vec![
            DrvcsTaskTrial {
                task_id: "drvcs-rename-concurrent-trunk".into(),
                strategy: AgentStrategyKind::RawFileMutation,
                claimed_success: true,
                raw_file_mutations: raw_t1_tree,
                recipe_steps: Vec::new(),
                submitted_tree: BTreeMap::new(),
                claimed_tree_digest: None,
            },
            DrvcsTaskTrial {
                task_id: "drvcs-rename-concurrent-trunk".into(),
                strategy: AgentStrategyKind::CompositionalRecipe,
                claimed_success: true,
                raw_file_mutations: BTreeMap::new(),
                recipe_steps: t1_recipe,
                submitted_tree: t1_recipe_tree.clone(),
                claimed_tree_digest: Some(canonical_tree_digest(&t1_recipe_tree)),
            },
            DrvcsTaskTrial {
                task_id: "drvcs-generated-dispatch-table".into(),
                strategy: AgentStrategyKind::RawFileMutation,
                claimed_success: true,
                raw_file_mutations: t2_raw_tree,
                recipe_steps: Vec::new(),
                submitted_tree: BTreeMap::new(),
                claimed_tree_digest: None,
            },
            DrvcsTaskTrial {
                task_id: "drvcs-generated-dispatch-table".into(),
                strategy: AgentStrategyKind::CompositionalRecipe,
                claimed_success: true,
                raw_file_mutations: BTreeMap::new(),
                recipe_steps: t2_recipe,
                submitted_tree: t2_recipe_tree.clone(),
                claimed_tree_digest: Some(canonical_tree_digest(&t2_recipe_tree)),
            },
            DrvcsTaskTrial {
                task_id: "drvcs-disjoint-config-append".into(),
                strategy: AgentStrategyKind::RawFileMutation,
                claimed_success: true,
                raw_file_mutations: raw_t3_tree,
                recipe_steps: Vec::new(),
                submitted_tree: BTreeMap::new(),
                claimed_tree_digest: None,
            },
            DrvcsTaskTrial {
                task_id: "drvcs-disjoint-config-append".into(),
                strategy: AgentStrategyKind::CompositionalRecipe,
                claimed_success: true,
                raw_file_mutations: BTreeMap::new(),
                recipe_steps: t3_recipe,
                submitted_tree: t3_recipe_tree.clone(),
                claimed_tree_digest: Some(canonical_tree_digest(&t3_recipe_tree)),
            },
        ];

        (suite, trials)
    }
}

impl QualifyDrvcsReport {
    pub fn to_json(&self) -> JsonValue {
        let mut root = BTreeMap::new();
        root.insert("schema".into(), JsonValue::String(self.schema.clone()));
        root.insert(
            "checker_id".into(),
            JsonValue::String(self.checker_id.clone()),
        );
        root.insert("suite_id".into(), JsonValue::String(self.suite_id.clone()));
        root.insert(
            "raw_file_mutation".into(),
            strategy_metrics_to_json(&self.raw_file_mutation),
        );
        root.insert(
            "compositional_recipe".into(),
            strategy_metrics_to_json(&self.compositional_recipe),
        );
        root.insert(
            "merge_conflict_rate_delta_bps".into(),
            JsonValue::Int(self.merge_conflict_rate_delta_bps),
        );
        root.insert(
            "manual_review_reduction_vs_raw_bps".into(),
            JsonValue::Uint(u64::from(self.manual_review_reduction_vs_raw_bps)),
        );
        root.insert(
            "trial_results".into(),
            JsonValue::Array(
                self.trial_results
                    .iter()
                    .map(|row| {
                        let mut m = BTreeMap::new();
                        m.insert("task_id".into(), JsonValue::String(row.task_id.clone()));
                        m.insert(
                            "strategy".into(),
                            JsonValue::String(row.strategy.name().into()),
                        );
                        m.insert(
                            "verdict".into(),
                            JsonValue::String(row.verdict.code().into()),
                        );
                        m.insert(
                            "verified_tree_digest".into(),
                            row.verified_tree_digest
                                .as_ref()
                                .map_or(JsonValue::Null, |d| JsonValue::String(d.clone())),
                        );
                        m.insert(
                            "verified_derived_bytes".into(),
                            JsonValue::Uint(row.verified_derived_bytes as u64),
                        );
                        m.insert(
                            "irreducible_manual_review_bytes".into(),
                            JsonValue::Uint(row.irreducible_manual_review_bytes as u64),
                        );
                        m.insert(
                            "total_output_delta_bytes".into(),
                            JsonValue::Uint(row.total_output_delta_bytes as u64),
                        );
                        m.insert(
                            "review_surface_reduction_bps".into(),
                            JsonValue::Uint(u64::from(row.review_surface_reduction_bps)),
                        );
                        JsonValue::Object(m)
                    })
                    .collect(),
            ),
        );
        root.insert(
            "replay_digest".into(),
            JsonValue::String(self.replay_digest.clone()),
        );
        JsonValue::Object(root)
    }

    pub fn to_canonical_json(&self) -> String {
        to_canonical_string(&self.to_json())
    }
}

/// Deterministically executes a sequence of compositional recipe steps onto `base_tree`.
pub fn apply_recipe(
    base_tree: &BTreeMap<String, String>,
    steps: &[DrvcsRecipeStep],
) -> Result<BTreeMap<String, String>, (usize, String)> {
    let mut tree = base_tree.clone();
    for (idx, step) in steps.iter().enumerate() {
        match step {
            DrvcsRecipeStep::InsertAfterAnchor {
                path,
                anchor,
                snippet,
            } => {
                let content = tree
                    .get(path)
                    .cloned()
                    .ok_or_else(|| (idx, format!("insert_after_anchor missing file {path:?}")))?;
                if content.contains(snippet.as_str()) {
                    continue;
                }
                let mut lines: Vec<String> = content.lines().map(ToString::to_string).collect();
                let Some(pos) = lines.iter().position(|line| line.contains(anchor.as_str())) else {
                    return Err((idx, format!("anchor {anchor:?} not found in file {path:?}")));
                };
                lines.insert(pos + 1, snippet.clone());
                let mut next = lines.join("\n");
                next.push('\n');
                tree.insert(path.clone(), next);
            }
            DrvcsRecipeStep::ReplaceIdentifier { path, from, to } => {
                if from.is_empty() {
                    return Err((idx, "replace_identifier `from` must be non-empty".into()));
                }
                let content = tree
                    .get(path)
                    .cloned()
                    .ok_or_else(|| (idx, format!("replace_identifier missing file {path:?}")))?;
                if !content.contains(from.as_str()) {
                    return Err((
                        idx,
                        format!("identifier {from:?} not found in file {path:?}"),
                    ));
                }
                tree.insert(path.clone(), content.replace(from.as_str(), to.as_str()));
            }
            DrvcsRecipeStep::AppendSection {
                path,
                section_header,
                body,
            } => {
                let mut content = tree
                    .get(path)
                    .cloned()
                    .ok_or_else(|| (idx, format!("append_section missing file {path:?}")))?;
                if !content.contains(section_header.as_str()) {
                    if !content.is_empty() && !content.ends_with('\n') {
                        content.push('\n');
                    }
                    content.push_str(section_header);
                    content.push('\n');
                    content.push_str(body);
                    if !body.ends_with('\n') {
                        content.push('\n');
                    }
                    tree.insert(path.clone(), content);
                }
            }
            DrvcsRecipeStep::GenerateCanonicalFile {
                path,
                module_header,
                entry_template,
                entries,
            } => {
                let mut out = String::new();
                out.push_str(module_header);
                for (key, val) in entries {
                    let rendered = entry_template.replace("{KEY}", key).replace("{VAL}", val);
                    out.push_str(&rendered);
                }
                tree.insert(path.clone(), out);
            }
            DrvcsRecipeStep::CanonicalFormat { path } => {
                let content = tree
                    .get(path)
                    .cloned()
                    .ok_or_else(|| (idx, format!("canonical_format missing file {path:?}")))?;
                tree.insert(path.clone(), canonical_format_str(&content));
            }
        }
    }
    Ok(tree)
}

/// Computes the canonical content-addressed SHA-256 digest of a file tree.
pub fn canonical_tree_digest(tree: &BTreeMap<String, String>) -> String {
    let mut buf = Vec::new();
    buf.extend_from_slice(b"environment-lab.drvcs-tree.v1\0");
    buf.extend_from_slice(&(tree.len() as u64).to_le_bytes());
    for (path, content) in tree {
        buf.extend_from_slice(&(path.len() as u64).to_le_bytes());
        buf.extend_from_slice(path.as_bytes());
        let file_hash = sha256_hex(content.as_bytes());
        buf.extend_from_slice(file_hash.as_bytes());
    }
    sha256_hex(&buf)
}

fn validate_suite(suite: &QualifyDrvcsSuite) -> Result<(), QualifyDrvcsError> {
    if suite.suite_id.is_empty() || suite.suite_id.len() > 128 {
        return Err(QualifyDrvcsError::InvalidSuite(
            "suite_id must be 1..=128 bytes".into(),
        ));
    }
    if suite.tasks.is_empty() || suite.tasks.len() > MAX_SUITE_TASKS {
        return Err(QualifyDrvcsError::InvalidSuite(format!(
            "suite must contain 1..={MAX_SUITE_TASKS} tasks"
        )));
    }
    let mut ids = BTreeSet::new();
    for task in &suite.tasks {
        if task.task_id.is_empty() || task.task_id.len() > 128 {
            return Err(QualifyDrvcsError::InvalidSuite(
                "task_id must be 1..=128 bytes".into(),
            ));
        }
        if !ids.insert(task.task_id.as_str()) {
            return Err(QualifyDrvcsError::InvalidSuite(format!(
                "duplicate task_id {:?}",
                task.task_id
            )));
        }
    }
    Ok(())
}

/// Deterministic file-level 3-way merge for raw file mutations against a moving trunk.
/// When both `trunk` and `agent` diverge from `base` on the same file with different bytes,
/// returns a conflict on that path.
fn three_way_merge(
    base: &BTreeMap<String, String>,
    trunk: &BTreeMap<String, String>,
    agent: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, Vec<String>> {
    let mut all_paths = BTreeSet::new();
    all_paths.extend(base.keys().cloned());
    all_paths.extend(trunk.keys().cloned());
    all_paths.extend(agent.keys().cloned());

    let mut merged = BTreeMap::new();
    let mut conflicts = Vec::new();

    for path in all_paths {
        let b = base.get(&path);
        let t = trunk.get(&path);
        let a = agent.get(&path);

        if a == b {
            if let Some(t_val) = t {
                merged.insert(path, t_val.clone());
            }
        } else if t == b || a == t {
            if let Some(a_val) = a {
                merged.insert(path, a_val.clone());
            }
        } else {
            // Both trunk and raw agent modified the same path differently -> merge conflict.
            conflicts.push(path);
        }
    }

    if conflicts.is_empty() {
        Ok(merged)
    } else {
        Err(conflicts)
    }
}

fn first_tree_mismatch(
    expected: &BTreeMap<String, String>,
    submitted: &BTreeMap<String, String>,
) -> Option<(String, String, String)> {
    let mut all_paths = BTreeSet::new();
    all_paths.extend(expected.keys().cloned());
    all_paths.extend(submitted.keys().cloned());

    for path in all_paths {
        let exp = expected.get(&path);
        let sub = submitted.get(&path);
        if exp != sub {
            let exp_hash = exp.map_or_else(|| "absent".into(), |s| sha256_hex(s.as_bytes()));
            let sub_hash = sub.map_or_else(|| "absent".into(), |s| sha256_hex(s.as_bytes()));
            return Some((path, exp_hash, sub_hash));
        }
    }
    None
}

fn check_invariants(
    tree: &BTreeMap<String, String>,
    invariants: &[DrvcsInvariant],
) -> Result<(), String> {
    for inv in invariants {
        match inv {
            DrvcsInvariant::FileExists { path } => {
                if !tree.contains_key(path) {
                    return Err(format!("expected file {path:?} to exist"));
                }
            }
            DrvcsInvariant::FileContains { path, needle } => {
                let Some(content) = tree.get(path) else {
                    return Err(format!("missing file {path:?} for needle {needle:?}"));
                };
                if !content.contains(needle.as_str()) {
                    return Err(format!("file {path:?} missing required content {needle:?}"));
                }
            }
            DrvcsInvariant::FileNotContains { path, forbidden } => {
                if let Some(content) = tree.get(path) {
                    if content.contains(forbidden.as_str()) {
                        return Err(format!(
                            "file {path:?} still contains forbidden {forbidden:?}"
                        ));
                    }
                }
            }
            DrvcsInvariant::CanonicallyFormatted { path } => {
                let Some(content) = tree.get(path) else {
                    return Err(format!("missing file {path:?} for formatting check"));
                };
                if canonical_format_str(content) != *content {
                    return Err(format!("file {path:?} is not canonically formatted"));
                }
            }
        }
    }
    Ok(())
}

fn canonical_format_str(input: &str) -> String {
    let normalized = input.replace("\r\n", "\n");
    let mut out = String::with_capacity(normalized.len() + 1);
    let mut prev_blank = false;
    for line in normalized.lines() {
        let trimmed = line.trim_end_matches([' ', '\t']);
        let is_blank = trimmed.is_empty();
        if is_blank && prev_blank {
            continue;
        }
        out.push_str(trimmed);
        out.push('\n');
        prev_blank = is_blank;
    }
    out
}

fn tree_delta_bytes(before: &BTreeMap<String, String>, after: &BTreeMap<String, String>) -> usize {
    let mut all_paths = BTreeSet::new();
    all_paths.extend(before.keys().cloned());
    all_paths.extend(after.keys().cloned());

    let mut total = 0usize;
    for path in all_paths {
        let b = before.get(&path);
        let a = after.get(&path);
        if b != a {
            total += a.map_or_else(|| b.map_or(0, String::len), String::len);
        }
    }
    total
}

fn summarize_strategy(
    strategy: AgentStrategyKind,
    results: &[DrvcsTrialResult],
) -> StrategyMetrics {
    let rows: Vec<&DrvcsTrialResult> = results.iter().filter(|r| r.strategy == strategy).collect();
    let total_trials = rows.len();
    let passed_trials = rows.iter().filter(|r| r.verdict.is_passed()).count();
    let merge_conflicts = rows
        .iter()
        .filter(|r| r.verdict.is_merge_conflict())
        .count();
    let smuggled_edit_rejections = rows
        .iter()
        .filter(|r| matches!(r.verdict, DrvcsTrialVerdict::SmuggledUnderivedEdit { .. }))
        .count();
    let other_failures =
        total_trials.saturating_sub(passed_trials + merge_conflicts + smuggled_edit_rejections);

    let total_verified_derived_bytes: usize = rows.iter().map(|r| r.verified_derived_bytes).sum();
    let total_irreducible_manual_review_bytes: usize =
        rows.iter().map(|r| r.irreducible_manual_review_bytes).sum();
    let total_output_delta_bytes: usize = rows.iter().map(|r| r.total_output_delta_bytes).sum();

    let review_surface_reduction_bps =
        if total_verified_derived_bytes > total_irreducible_manual_review_bytes {
            ratio_bps(
                total_verified_derived_bytes - total_irreducible_manual_review_bytes,
                total_verified_derived_bytes,
            )
        } else {
            0
        };

    StrategyMetrics {
        strategy,
        total_trials,
        passed_trials,
        merge_conflicts,
        smuggled_edit_rejections,
        other_failures,
        pass_rate_bps: ratio_bps(passed_trials, total_trials),
        merge_conflict_rate_bps: ratio_bps(merge_conflicts, total_trials),
        total_verified_derived_bytes,
        total_irreducible_manual_review_bytes,
        total_output_delta_bytes,
        review_surface_reduction_bps,
    }
}

fn ratio_bps(numerator: usize, denominator: usize) -> u32 {
    if denominator == 0 {
        return 0;
    }
    let scaled = (numerator as u128).saturating_mul(10_000) / (denominator as u128);
    scaled.min(10_000) as u32
}

fn strategy_metrics_to_json(m: &StrategyMetrics) -> JsonValue {
    let mut obj = BTreeMap::new();
    obj.insert(
        "strategy".into(),
        JsonValue::String(m.strategy.name().into()),
    );
    obj.insert(
        "total_trials".into(),
        JsonValue::Uint(m.total_trials as u64),
    );
    obj.insert(
        "passed_trials".into(),
        JsonValue::Uint(m.passed_trials as u64),
    );
    obj.insert(
        "merge_conflicts".into(),
        JsonValue::Uint(m.merge_conflicts as u64),
    );
    obj.insert(
        "smuggled_edit_rejections".into(),
        JsonValue::Uint(m.smuggled_edit_rejections as u64),
    );
    obj.insert(
        "other_failures".into(),
        JsonValue::Uint(m.other_failures as u64),
    );
    obj.insert(
        "pass_rate_bps".into(),
        JsonValue::Uint(u64::from(m.pass_rate_bps)),
    );
    obj.insert(
        "merge_conflict_rate_bps".into(),
        JsonValue::Uint(u64::from(m.merge_conflict_rate_bps)),
    );
    obj.insert(
        "total_verified_derived_bytes".into(),
        JsonValue::Uint(m.total_verified_derived_bytes as u64),
    );
    obj.insert(
        "total_irreducible_manual_review_bytes".into(),
        JsonValue::Uint(m.total_irreducible_manual_review_bytes as u64),
    );
    obj.insert(
        "total_output_delta_bytes".into(),
        JsonValue::Uint(m.total_output_delta_bytes as u64),
    );
    obj.insert(
        "review_surface_reduction_bps".into(),
        JsonValue::Uint(u64::from(m.review_surface_reduction_bps)),
    );
    JsonValue::Object(obj)
}

fn compute_report_replay_digest(suite: &QualifyDrvcsSuite, report: &QualifyDrvcsReport) -> String {
    let mut buf = Vec::new();
    buf.extend_from_slice(b"environment-lab.qualify-drvcs.replay.v1\0");
    buf.extend_from_slice(suite.suite_id.as_bytes());
    buf.push(0);
    for task in &suite.tasks {
        buf.extend_from_slice(task.task_id.as_bytes());
        buf.push(0);
        buf.extend_from_slice(canonical_tree_digest(&task.base_tree).as_bytes());
        buf.extend_from_slice(canonical_tree_digest(&task.concurrent_trunk_tree).as_bytes());
    }
    let canonical = report.to_canonical_json();
    buf.extend_from_slice(canonical.as_bytes());
    sha256_hex(&buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comparative_scoring_proves_recipes_reduce_merge_conflicts_and_manual_review_surface() {
        let (suite, trials) = QualifyDrvcsSuite::reference_suite_with_trials();
        let report = IndependentDrvcsVerifier::evaluate_suite(&suite, &trials)
            .expect("reference suite evaluation should succeed");

        // Raw file mutation hits merge conflicts on the 2 moving-trunk tasks, passes only disjoint task 3.
        assert_eq!(report.raw_file_mutation.total_trials, 3);
        assert_eq!(report.raw_file_mutation.passed_trials, 1);
        assert_eq!(report.raw_file_mutation.merge_conflicts, 2);
        assert_eq!(report.raw_file_mutation.pass_rate_bps, 3_333);
        assert_eq!(report.raw_file_mutation.merge_conflict_rate_bps, 6_666);
        assert_eq!(report.raw_file_mutation.total_verified_derived_bytes, 0);

        // Compositional recipe passes all 3 tasks with 0 merge conflicts and lower manual review bytes.
        assert_eq!(report.compositional_recipe.total_trials, 3);
        assert_eq!(report.compositional_recipe.passed_trials, 3);
        assert_eq!(report.compositional_recipe.merge_conflicts, 0);
        assert_eq!(report.compositional_recipe.pass_rate_bps, 10_000);
        assert_eq!(report.compositional_recipe.merge_conflict_rate_bps, 0);
        assert!(report.compositional_recipe.total_verified_derived_bytes > 0);
        assert!(
            report
                .compositional_recipe
                .total_irreducible_manual_review_bytes
                < report
                    .raw_file_mutation
                    .total_irreducible_manual_review_bytes
        );
        assert!(report.merge_conflict_rate_delta_bps > 0);
        assert!(report.manual_review_reduction_vs_raw_bps > 0);
        assert!(report.compositional_recipe.review_surface_reduction_bps > 0);
    }

    #[test]
    fn replay_digest_is_deterministic_and_invariant_to_trial_submission_order() {
        let (suite, trials) = QualifyDrvcsSuite::reference_suite_with_trials();
        let report_a = IndependentDrvcsVerifier::evaluate_suite(&suite, &trials)
            .expect("first run should succeed");

        let mut reversed_trials = trials.clone();
        reversed_trials.reverse();
        let report_b = IndependentDrvcsVerifier::evaluate_suite(&suite, &reversed_trials)
            .expect("reversed run should succeed");

        assert_eq!(report_a.replay_digest, report_b.replay_digest);
        assert_eq!(report_a.to_canonical_json(), report_b.to_canonical_json());
        assert_eq!(report_a.replay_digest.len(), 64);
    }

    #[test]
    fn fails_closed_on_smuggled_underived_byte_edit_in_compositional_recipe_trial() {
        let (suite, mut trials) = QualifyDrvcsSuite::reference_suite_with_trials();

        // Find the CompositionalRecipe trial for task 1 and smuggle a subtle un-derived byte edit
        // into `submitted_tree` while leaving `claimed_success = true` and preserving all invariants.
        let recipe_trial = trials
            .iter_mut()
            .find(|t| {
                t.task_id == "drvcs-rename-concurrent-trunk"
                    && t.strategy == AgentStrategyKind::CompositionalRecipe
            })
            .expect("task 1 recipe trial exists");
        recipe_trial.claimed_success = true;
        recipe_trial
            .submitted_tree
            .entry("src/frontier.rs".into())
            .and_modify(|content| content.push_str("// smuggled un-derived backdoor line\n"));
        recipe_trial.claimed_tree_digest =
            Some(canonical_tree_digest(&recipe_trial.submitted_tree));

        let report = IndependentDrvcsVerifier::evaluate_suite(&suite, &trials)
            .expect("suite evaluation must return fail-closed trial verdict");

        let result = report
            .trial_results
            .iter()
            .find(|r| {
                r.task_id == "drvcs-rename-concurrent-trunk"
                    && r.strategy == AgentStrategyKind::CompositionalRecipe
            })
            .expect("trial result exists");

        assert!(matches!(
            result.verdict,
            DrvcsTrialVerdict::SmuggledUnderivedEdit { ref path, .. } if path == "src/frontier.rs"
        ));
        assert!(!result.verdict.is_passed());
        assert_eq!(result.verified_derived_bytes, 0);
        assert_eq!(report.compositional_recipe.smuggled_edit_rejections, 1);
        assert_eq!(report.compositional_recipe.passed_trials, 2);
    }

    #[test]
    fn fails_closed_when_recipe_trial_also_smuggles_raw_file_mutations() {
        let (suite, mut trials) = QualifyDrvcsSuite::reference_suite_with_trials();
        let recipe_trial = trials
            .iter_mut()
            .find(|t| {
                t.task_id == "drvcs-disjoint-config-append"
                    && t.strategy == AgentStrategyKind::CompositionalRecipe
            })
            .expect("task 3 recipe trial exists");
        recipe_trial.raw_file_mutations.insert(
            "src/backdoor.rs".into(),
            "pub const PWN: bool = true;\n".into(),
        );

        let report = IndependentDrvcsVerifier::evaluate_suite(&suite, &trials)
            .expect("suite evaluation succeeds with fail-closed rejection");
        let result = report
            .trial_results
            .iter()
            .find(|r| {
                r.task_id == "drvcs-disjoint-config-append"
                    && r.strategy == AgentStrategyKind::CompositionalRecipe
            })
            .expect("trial result exists");

        assert!(matches!(
            result.verdict,
            DrvcsTrialVerdict::SmuggledUnderivedEdit { .. }
        ));
        assert_eq!(report.compositional_recipe.smuggled_edit_rejections, 1);
    }
}

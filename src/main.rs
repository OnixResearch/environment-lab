//! Imperative CLI, serialization, single-use lockbox ledger I/O, and fresh-directory publication shell.

use std::collections::BTreeMap;
use std::env;
use std::fmt::Write as FmtWrite;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, Write as IoWrite};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use environment_lab::chronological::{
    compare_chronological_observations, ChronologicalComparisonReport,
};
use environment_lab::consumers::{
    adapt_and_check_live_rust_row, adapt_and_check_python_sim_row, build_adapter_timing_json,
    compare_two_consumers, parse_family_contracts, parse_live_rust_receipts,
    parse_python_sim_receipts, parse_two_consumer_manifest, run_adapter_boundary_controls,
    AdapterTimingEntry, TwoConsumerComparisonReport, TwoConsumerManifest, PROFILE_LIVE_RUST_EVAL,
    PROFILE_PYTHON_SIM,
};
use environment_lab::epistemic_foraging::{
    build_epistemic_export_receipt, epistemic_lockbox_spec, generate_epistemic_lockbox,
    grade_epistemic_lockbox_submission, parse_epistemic_manifest, parse_epistemic_submission,
    parse_sealed_epistemic_contracts, qualify_epistemic_foraging,
    verify_epistemic_population_integrity, verify_epistemic_public_tasks_zero_leak_manifest,
    EpisodeQueryOracle, EpistemicForagingQualificationReport, EpistemicPopulationManifest,
    GradedEpistemicLockboxBundle, MemoryEntry, EPISTEMIC_LOCKBOX_ID,
};
use environment_lab::epistemic_foraging_v2::{
    build_epistemic_v2_export_receipt, generate_epistemic_v2_lockbox,
    grade_epistemic_v2_lockbox_submission, parse_epistemic_v2_manifest,
    parse_epistemic_v2_submission, parse_sealed_epistemic_v2_contracts,
    qualify_epistemic_foraging_v2, verify_epistemic_v2_population_integrity,
    verify_epistemic_v2_public_tasks_zero_leak, AssertionEvent, EpisodeV2OracleSession,
    EpistemicV2PopulationManifest, GradedEpistemicV2LockboxBundle, EPISTEMIC_V2_LOCKBOX_V1_ID,
};
use environment_lab::formal_git::{qualify_formal_git_checker, FormalGitQualificationReport};
use environment_lab::json::{
    parse_bounded_bytes, to_canonical_string, to_pretty_string, JsonValue, ParseLimits,
};
use environment_lab::latent_multihop_lockbox::{
    build_latent_multihop_export_receipt, generate_latent_multihop_lockbox,
    grade_latent_multihop_submission, parse_latent_multihop_sealed_contracts,
    parse_latent_multihop_submission, verify_latent_multihop_public_zero_leak,
    LatentMultiHopManifest, LATENT_MULTIHOP_LOCKBOX_ID,
};
use environment_lab::lockbox_calibration::{
    audit_lockbox_calibration, CalibrationAuditRequest, CalibrationThresholds, HeadroomInput,
    RuleKillInput, DEFAULT_MAX_BASELINE_SOLVE_RATE, DEFAULT_MAX_RULE_KILL_RATE,
    DEFAULT_MIN_BASELINE_SOLVE_RATE, DEFAULT_MIN_HEADROOM_RATIO,
};
use environment_lab::native_repair::{
    qualify_native_repair_checker, NativeRepairQualificationReport,
};
use environment_lab::noble_lineage_lockbox_v1::{
    build_noble_lineage_v1_export_receipt, generate_noble_lineage_v1_lockbox,
    grade_noble_lineage_v1_submission, parse_noble_lineage_v1_sealed_contracts,
    parse_noble_lineage_v1_submission, verify_noble_lineage_v1_public_zero_leak,
    NobleLineageV1Manifest, NOBLE_LINEAGE_LOCKBOX_V1_ID,
};
use environment_lab::noble_ssa0_lockbox::{
    build_noble_ssa0_export_receipt, generate_noble_ssa0_lockbox, grade_noble_ssa0_submission,
    parse_noble_ssa0_sealed_contracts, parse_noble_ssa0_submission,
    verify_noble_ssa0_public_zero_leak, NobleSsa0Manifest, NOBLE_SSA0_LOCKBOX_ID,
};
use environment_lab::prompt_lint::lint_lockbox_pack;
use environment_lab::python_algo_lockbox::{
    build_python_algo_export_receipt, generate_python_algo_lockbox, grade_python_algo_outcomes,
    parse_sealed_contracts_bytes as parse_python_algo_sealed_contracts,
    verify_python_algo_public_zero_leak, PyAlgoErrorCode, PyAlgoManifest, PyAlgoSubmission,
    SealedPyAlgoContract, SinglePyEvalOutcome, PYTHON_ALGO_LOCKBOX_ID,
};
use environment_lab::python_algo_t2_lockbox::{
    generate_python_algo_t2_lockbox_with_cohorts, PYTHON_ALGO_T2_LOCKBOX_ID, PYTHON_ALGO_T2_SCHEMAS,
};
use environment_lab::python_algo_t3_lockbox::{
    generate_python_algo_t3_lockbox_with_cohorts, PYTHON_ALGO_T3_LOCKBOX_ID, PYTHON_ALGO_T3_SCHEMAS,
};
use environment_lab::python_algo_t4_lockbox::{
    generate_python_algo_t4_lockbox_with_cohorts, PYTHON_ALGO_T4_LOCKBOX_ID, PYTHON_ALGO_T4_SCHEMAS,
};
use environment_lab::python_algo_tiered::{
    build_tiered_export_receipt, grade_tiered_outcomes, parse_tiered_sealed_contracts_bytes,
    verify_tiered_public_zero_leak, CohortCount, GeneratedTieredPyAlgoLockbox, GradeAttempt,
    TieredPyAlgoManifest, TieredSchemas,
};
use environment_lab::noble_nssa_t2_lockbox::{
    build_noble_nssa_t2_export_receipt, classify_noble_nssa_static_or_runtime_error,
    generate_noble_nssa_t2_lockbox_with_cohorts, generate_noble_nssa_t2_ood_lockbox_with_cohorts,
    grade_noble_nssa_t2_outcomes, parse_noble_nssa_t2_sealed_contracts_bytes,
    verify_noble_nssa_t2_public_zero_leak, GeneratedNobleNssaT2Lockbox, NobleNssaT2Manifest,
    SealedNobleNssaContract, NOBLE_NSSA_T2_LOCKBOX_ID, NOBLE_NSSA_T2_OOD_LOCKBOX_ID,
};
use environment_lab::noble_nssa_t3_epoch_lockbox::{
    generate_noble_nssa_t3_epoch_lockbox, EpochIndex, NOBLE_NSSA_T3_EPOCH_LOCKBOX_ID,
};
use environment_lab::python_repo_t2_lockbox::{
    build_python_repo_t2_export_receipt, generate_python_repo_t2_lockbox_with_cohorts,
    grade_python_repo_t2_outcomes, parse_python_repo_t2_sealed_contracts_bytes,
    verify_python_repo_t2_public_zero_leak, GeneratedPyRepoT2Lockbox, PyRepoT2Manifest,
    SealedPyRepoContract, PYTHON_REPO_T2_LOCKBOX_ID,
};
use environment_lab::rsi::{
    build_export_receipt, grade_lockbox_submission, parse_manifest, parse_reference_traces,
    parse_sealed_contracts, parse_submission, qualify_rsi_checker, verify_population_integrity,
    verify_public_tasks_zero_leak, GradedLockboxBundle, LockboxLedger, PopulationManifest,
    QualificationReport,
};
use environment_lab::rwkv_walls::{
    generate_rwkv_walls_lockbox, grade_rwkv_walls_submission, parse_rwkv_walls_sealed_contracts,
    parse_rwkv_walls_submission, verify_rwkv_walls_public_zero_leak, RwkvWallsManifest,
    RWKV_WALLS_LOCKBOX_ID,
};
use environment_lab::sha256::sha256_hex;
use environment_lab::stacked_egglog_rsi_lockbox::{
    build_stacked_egglog_rsi_export_receipt, generate_stacked_egglog_rsi_lockbox,
    grade_stacked_egglog_rsi_submission, parse_stacked_egglog_rsi_sealed_contracts,
    parse_stacked_egglog_rsi_submission, verify_stacked_egglog_rsi_public_zero_leak,
    StackedEgglogRsiManifest, STACKED_EGGLOG_RSI_LOCKBOX_ID,
};
use environment_lab::stacked_egglog_rsi_lockbox_v2::{
    build_stacked_egglog_rsi_v2_export_receipt, generate_stacked_egglog_rsi_v2_lockbox,
    grade_stacked_egglog_rsi_v2_submission, parse_stacked_egglog_rsi_v2_sealed_contracts,
    parse_stacked_egglog_rsi_v2_submission, verify_stacked_egglog_rsi_v2_public_zero_leak,
    StackedEgglogRsiV2Manifest, STACKED_EGGLOG_RSI_LOCKBOX_V2_ID,
};
use environment_lab::stacked_egglog_rsi_lockbox_v3::{
    build_stacked_egglog_rsi_v3_export_receipt, generate_stacked_egglog_rsi_v3_lockbox,
    grade_stacked_egglog_rsi_v3_submission, parse_stacked_egglog_rsi_v3_sealed_contracts,
    parse_stacked_egglog_rsi_v3_submission, verify_stacked_egglog_rsi_v3_public_zero_leak,
    StackedEgglogRsiV3Manifest, STACKED_EGGLOG_RSI_LOCKBOX_V3_ID,
};
use environment_lab::swe_serve::{qualify_swe_serve_checker, SweServeQualificationReport};
use environment_lab::tts_gen5_lockbox::{
    generate_tts_gen5_lockbox, grade_tts_gen5_submission, parse_tts_gen5_sealed_contracts,
    parse_tts_gen5_submission, verify_tts_gen5_public_zero_leak, TtsGen5Manifest,
    TTS_GEN5_LOCKBOX_ID,
};
use environment_lab::web_observation::{
    compare_web_observation_formats, WebObservationComparisonReport,
};
use environment_lab::zero_chk_sym_lockbox::{
    build_zero_chk_sym_export_receipt, generate_zero_chk_sym_lockbox,
    grade_zero_chk_sym_submission, parse_zero_chk_sym_sealed_contracts,
    parse_zero_chk_sym_submission, verify_zero_chk_sym_public_zero_leak, ZeroChkSymManifest,
    ZERO_CHK_SYM_LOCKBOX_ID, ZERO_CHK_SYM_LOCKBOX_ID_V2, ZERO_CHK_SYM_LOCKBOX_ID_V3,
    ZERO_CHK_SYM_LOCKBOX_ID_V4, ZERO_CHK_SYM_LOCKBOX_ID_V5, ZERO_CHK_SYM_LOCKBOX_ID_V6,
    ZERO_CHK_SYM_LOCKBOX_ID_V7,
};
use environment_lab::{compare, fixture, ArmResult, Candidate, Suite};

const DEFAULT_POPULATION_DIR: &str = "populations/envlab-nontrivial-lockbox-v1";
const DEFAULT_SEALED_DIR: &str = "protected/envlab-nontrivial-lockbox-v1";
const DEFAULT_EPISTEMIC_POPULATION_DIR: &str = "populations/envlab-epistemic-foraging-lockbox-v1";
const DEFAULT_EPISTEMIC_SEALED_DIR: &str = "protected/envlab-epistemic-foraging-lockbox-v1";
const DEFAULT_EPISTEMIC_V2_POPULATION_DIR: &str =
    "populations/envlab-epistemic-foraging-v2-lockbox-v1";
const DEFAULT_EPISTEMIC_V2_SEALED_DIR: &str = "protected/envlab-epistemic-foraging-v2-lockbox-v1";
const DEFAULT_TWO_CONSUMER_DIR: &str = "populations/two-consumer-nontrivial-v1";

const HELP: &str = "Environment Lab: independently checked task environments and RSI lockbox evaluator\n\nUsage:\n  environment-lab benchmark --out NEW_DIRECTORY\n  environment-lab qualify-rsi-checker [--population-dir DIR] [--sealed-dir DIR] --out NEW_DIRECTORY\n  environment-lab export-rsi-tasks [--population-dir DIR] --out NEW_DIRECTORY\n  environment-lab grade-rsi-submission --submission FILE --lockbox-ledger FILE [--population-dir DIR] [--sealed-dir DIR] [--timestamp RFC3339_UTC] --out NEW_DIRECTORY\n  environment-lab compare-consumer-profiles [--corpus-dir DIR] [--timing-out FILE] --out NEW_DIRECTORY\n  environment-lab qualify-native-repair --out NEW_DIRECTORY\n  environment-lab qualify-swe-serve --out NEW_DIRECTORY\n  environment-lab compare-chronological-observations --out NEW_DIRECTORY\n  environment-lab qualify-formal-git --out NEW_DIRECTORY\n  environment-lab compare-web-observations --out NEW_DIRECTORY\n  environment-lab qualify-epistemic-foraging --out NEW_DIRECTORY\n  environment-lab seal-epistemic-foraging-lockbox [--lockbox-id ID] [--population-dir DIR] [--sealed-dir DIR]\n  environment-lab export-epistemic-foraging-tasks [--population-dir DIR] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab grade-epistemic-foraging-submission --submission FILE --lockbox-ledger FILE [--population-dir DIR] [--sealed-dir DIR] [--timestamp RFC3339_UTC] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab serve-epistemic-foraging-oracle [--population-dir DIR] [--sealed-dir DIR]\n  environment-lab qualify-epistemic-foraging-v2 --out NEW_DIRECTORY\n  environment-lab seal-epistemic-foraging-v2-lockbox [--lockbox-id ID] [--population-dir DIR] [--sealed-dir DIR]\n  environment-lab export-epistemic-foraging-v2-tasks [--population-dir DIR] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab grade-epistemic-foraging-v2-submission --submission FILE --lockbox-ledger FILE [--population-dir DIR] [--sealed-dir DIR] [--timestamp RFC3339_UTC] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab serve-epistemic-foraging-v2-oracle [--population-dir DIR] [--sealed-dir DIR]\n  environment-lab seal-tts-gen5-lockbox [--lockbox-id ID] [--population-dir DIR] [--sealed-dir DIR]\n  environment-lab export-tts-gen5-tasks [--population-dir DIR] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab grade-tts-gen5-submission --submission FILE --lockbox-ledger FILE [--population-dir DIR] [--sealed-dir DIR] [--timestamp RFC3339_UTC] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab seal-zero-chk-sym-lockbox [--lockbox-id ID] [--population-dir DIR] [--sealed-dir DIR]\n  environment-lab export-zero-chk-sym-tasks [--population-dir DIR] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab grade-zero-chk-sym-submission --submission FILE --lockbox-ledger FILE [--population-dir DIR] [--sealed-dir DIR] [--timestamp RFC3339_UTC] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab seal-latent-multihop-lockbox [--lockbox-id ID] [--population-dir DIR] [--sealed-dir DIR]\n  environment-lab export-latent-multihop-tasks [--population-dir DIR] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab grade-latent-multihop-submission --submission FILE --lockbox-ledger FILE [--population-dir DIR] [--sealed-dir DIR] [--timestamp RFC3339_UTC] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab seal-stacked-egglog-rsi-lockbox [--lockbox-id ID] [--population-dir DIR] [--sealed-dir DIR]\n  environment-lab export-stacked-egglog-rsi-tasks [--population-dir DIR] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab grade-stacked-egglog-rsi-submission --submission FILE --lockbox-ledger FILE [--population-dir DIR] [--sealed-dir DIR] [--timestamp RFC3339_UTC] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab seal-stacked-egglog-rsi-v2-lockbox [--lockbox-id ID] [--population-dir DIR] [--sealed-dir DIR]\n  environment-lab export-stacked-egglog-rsi-v2-tasks [--population-dir DIR] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab grade-stacked-egglog-rsi-v2-submission --submission FILE --lockbox-ledger FILE [--population-dir DIR] [--sealed-dir DIR] [--timestamp RFC3339_UTC] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab seal-stacked-egglog-rsi-v3-lockbox [--lockbox-id ID] [--population-dir DIR] [--sealed-dir DIR]\n  environment-lab export-stacked-egglog-rsi-v3-tasks [--population-dir DIR] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab grade-stacked-egglog-rsi-v3-submission --submission FILE --lockbox-ledger FILE [--population-dir DIR] [--sealed-dir DIR] [--timestamp RFC3339_UTC] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab seal-noble-lineage-v1-lockbox [--lockbox-id ID] [--population-dir DIR] [--sealed-dir DIR]\n  environment-lab export-noble-lineage-v1-tasks [--population-dir DIR] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab grade-noble-lineage-v1-submission --submission FILE --lockbox-ledger FILE [--population-dir DIR] [--sealed-dir DIR] [--timestamp RFC3339_UTC] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab seal-noble-ssa0-lockbox [--lockbox-id ID] [--population-dir DIR] [--sealed-dir DIR]\n  environment-lab export-noble-ssa0-tasks [--population-dir DIR] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab grade-noble-ssa0-submission --submission FILE --lockbox-ledger FILE [--population-dir DIR] [--sealed-dir DIR] [--timestamp RFC3339_UTC] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab seal-python-algo-lockbox [--lockbox-id ID] [--population-dir DIR] [--sealed-dir DIR]\n  environment-lab export-python-algo-tasks [--population-dir DIR] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab grade-python-algo-submission --submission FILE --lockbox-ledger FILE [--population-dir DIR] [--sealed-dir DIR] [--timestamp RFC3339_UTC] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab seal-python-algo-t2-lockbox [--lockbox-id ID] [--cohorts N] [--population-dir DIR] [--sealed-dir DIR]\n  environment-lab export-python-algo-t2-tasks [--population-dir DIR] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab grade-python-algo-t2-submission --submission FILE --lockbox-ledger FILE [--population-dir DIR] [--sealed-dir DIR] [--timestamp RFC3339_UTC] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab seal-python-algo-t3-lockbox [--lockbox-id ID] [--cohorts N] [--population-dir DIR] [--sealed-dir DIR]\n  environment-lab export-python-algo-t3-tasks [--population-dir DIR] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab grade-python-algo-t3-submission --submission FILE --lockbox-ledger FILE [--population-dir DIR] [--sealed-dir DIR] [--timestamp RFC3339_UTC] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab seal-python-algo-t4-lockbox [--lockbox-id ID] [--cohorts N] [--population-dir DIR] [--sealed-dir DIR]\n  environment-lab export-python-algo-t4-tasks [--population-dir DIR] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab grade-python-algo-t4-submission --submission FILE --lockbox-ledger FILE [--population-dir DIR] [--sealed-dir DIR] [--timestamp RFC3339_UTC] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab seal-python-repo-t2-lockbox [--lockbox-id ID] [--cohorts N] [--population-dir DIR] [--sealed-dir DIR]\n  environment-lab export-python-repo-t2-tasks [--population-dir DIR] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab grade-python-repo-t2-submission --submission FILE --lockbox-ledger FILE [--population-dir DIR] [--sealed-dir DIR] [--timestamp RFC3339_UTC] (--out|--out-dir) NEW_DIRECTORY\n  environment-lab lint-prompts --population DIR [--out NEW_DIRECTORY]\n  environment-lab audit-lockbox-calibration --verdict FILE [--public-tasks FILE] [--lockbox-ledger FILE] [--baseline-arm ID] [--rule-kill-arm ID | --rule-kill-rate FLOAT] [--baseline-cost FLOAT --reference-cost FLOAT | --headroom-ratio FLOAT] [--min-baseline-rate FLOAT] [--max-baseline-rate FLOAT] [--max-rule-kill-rate FLOAT] [--min-headroom FLOAT] [--require-rule-kill] [--require-consumed-ledger] [--require-headroom] [--out NEW_DIRECTORY]\n  environment-lab --help\n\n--cohorts N (python-algo-t2/t3/t4 seal only): 4..=32 cohorts x 4 tasks (default 8 = 32 tasks, 512 hidden tests/arm; 16 = 64 tasks, 1024 hidden tests/arm).\n\nEvery command requires a new --out directory whose parent already exists.\nAll artifacts are written completely before creating an empty COMPLETE marker.\n";

enum Command {
    Help,
    Benchmark(PathBuf),
    QualifyRsiChecker {
        population_dir: PathBuf,
        sealed_dir: PathBuf,
        out: PathBuf,
    },
    ExportRsiTasks {
        population_dir: PathBuf,
        out: PathBuf,
    },
    GradeRsiSubmission {
        submission: PathBuf,
        lockbox_ledger: PathBuf,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
        timestamp: Option<String>,
        out: PathBuf,
    },
    CompareConsumerProfiles {
        corpus_dir: PathBuf,
        timing_out: Option<PathBuf>,
        out: PathBuf,
    },
    QualifyNativeRepair(PathBuf),
    QualifySweServe(PathBuf),
    CompareChronologicalObservations(PathBuf),
    QualifyFormalGit(PathBuf),
    CompareWebObservations(PathBuf),
    QualifyEpistemicForaging(PathBuf),
    SealEpistemicForagingLockbox {
        lockbox_id: String,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
    },
    ExportEpistemicForagingTasks {
        population_dir: PathBuf,
        out: PathBuf,
    },
    GradeEpistemicForagingSubmission {
        submission: PathBuf,
        lockbox_ledger: PathBuf,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
        timestamp: Option<String>,
        out: PathBuf,
    },
    ServeEpistemicForagingOracle {
        population_dir: PathBuf,
        sealed_dir: PathBuf,
    },
    QualifyEpistemicForagingV2(PathBuf),
    SealEpistemicForagingV2Lockbox {
        lockbox_id: String,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
    },
    ExportEpistemicForagingV2Tasks {
        population_dir: PathBuf,
        out: PathBuf,
    },
    GradeEpistemicForagingV2Submission {
        submission: PathBuf,
        lockbox_ledger: PathBuf,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
        timestamp: Option<String>,
        out: PathBuf,
    },
    ServeEpistemicForagingV2Oracle {
        population_dir: PathBuf,
        sealed_dir: PathBuf,
    },
    SealRwkvWallsLockbox {
        lockbox_id: String,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
    },
    ExportRwkvWallsTasks {
        population_dir: PathBuf,
        out: PathBuf,
    },
    GradeRwkvWallsSubmission {
        submission: PathBuf,
        lockbox_ledger: PathBuf,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
        timestamp: Option<String>,
        out: PathBuf,
    },
    SealTtsGen5Lockbox {
        lockbox_id: String,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
    },
    ExportTtsGen5Tasks {
        population_dir: PathBuf,
        out: PathBuf,
    },
    GradeTtsGen5Submission {
        submission: PathBuf,
        lockbox_ledger: PathBuf,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
        timestamp: Option<String>,
        out: PathBuf,
    },
    SealZeroChkSymLockbox {
        lockbox_id: String,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
    },
    ExportZeroChkSymTasks {
        population_dir: PathBuf,
        out: PathBuf,
    },
    GradeZeroChkSymSubmission {
        submission: PathBuf,
        lockbox_ledger: PathBuf,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
        timestamp: Option<String>,
        out: PathBuf,
    },
    SealLatentMultiHopLockbox {
        lockbox_id: String,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
    },
    ExportLatentMultiHopTasks {
        population_dir: PathBuf,
        out: PathBuf,
    },
    GradeLatentMultiHopSubmission {
        submission: PathBuf,
        lockbox_ledger: PathBuf,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
        timestamp: Option<String>,
        out: PathBuf,
    },
    LintPrompts {
        population_dir: PathBuf,
        out: Option<PathBuf>,
    },
    AuditLockboxCalibration {
        verdict: PathBuf,
        public_tasks: Option<PathBuf>,
        lockbox_ledger: Option<PathBuf>,
        request: CalibrationAuditRequest,
        out: Option<PathBuf>,
    },
    SealStackedEgglogRsiLockbox {
        lockbox_id: String,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
    },
    ExportStackedEgglogRsiTasks {
        population_dir: PathBuf,
        out: PathBuf,
    },
    GradeStackedEgglogRsiSubmission {
        submission: PathBuf,
        lockbox_ledger: PathBuf,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
        timestamp: Option<String>,
        out: PathBuf,
    },
    SealStackedEgglogRsiV2Lockbox {
        lockbox_id: String,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
    },
    ExportStackedEgglogRsiV2Tasks {
        population_dir: PathBuf,
        out: PathBuf,
    },
    GradeStackedEgglogRsiV2Submission {
        submission: PathBuf,
        lockbox_ledger: PathBuf,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
        timestamp: Option<String>,
        out: PathBuf,
    },
    SealStackedEgglogRsiV3Lockbox {
        lockbox_id: String,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
    },
    ExportStackedEgglogRsiV3Tasks {
        population_dir: PathBuf,
        out: PathBuf,
    },
    GradeStackedEgglogRsiV3Submission {
        submission: PathBuf,
        lockbox_ledger: PathBuf,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
        timestamp: Option<String>,
        out: PathBuf,
    },
    SealNobleLineageV1Lockbox {
        lockbox_id: String,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
    },
    ExportNobleLineageV1Tasks {
        population_dir: PathBuf,
        out: PathBuf,
    },
    GradeNobleLineageV1Submission {
        submission: PathBuf,
        lockbox_ledger: PathBuf,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
        timestamp: Option<String>,
        out: PathBuf,
    },
    SealNobleSsa0Lockbox {
        lockbox_id: String,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
    },
    ExportNobleSsa0Tasks {
        population_dir: PathBuf,
        out: PathBuf,
    },
    GradeNobleSsa0Submission {
        submission: PathBuf,
        lockbox_ledger: PathBuf,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
        timestamp: Option<String>,
        out: PathBuf,
    },
    SealPythonAlgoLockbox {
        lockbox_id: String,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
    },
    ExportPythonAlgoTasks {
        population_dir: PathBuf,
        out: PathBuf,
    },
    GradePythonAlgoSubmission {
        submission: PathBuf,
        lockbox_ledger: PathBuf,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
        timestamp: Option<String>,
        out: PathBuf,
    },
    SealPythonAlgoT2Lockbox {
        lockbox_id: String,
        cohorts: CohortCount,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
    },
    ExportPythonAlgoT2Tasks {
        population_dir: PathBuf,
        out: PathBuf,
    },
    GradePythonAlgoT2Submission {
        submission: PathBuf,
        lockbox_ledger: PathBuf,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
        timestamp: Option<String>,
        out: PathBuf,
    },
    SealPythonAlgoT3Lockbox {
        lockbox_id: String,
        cohorts: CohortCount,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
    },
    ExportPythonAlgoT3Tasks {
        population_dir: PathBuf,
        out: PathBuf,
    },
    GradePythonAlgoT3Submission {
        submission: PathBuf,
        lockbox_ledger: PathBuf,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
        timestamp: Option<String>,
        out: PathBuf,
    },
    SealPythonAlgoT4Lockbox {
        lockbox_id: String,
        cohorts: CohortCount,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
    },
    ExportPythonAlgoT4Tasks {
        population_dir: PathBuf,
        out: PathBuf,
    },
    GradePythonAlgoT4Submission {
        submission: PathBuf,
        lockbox_ledger: PathBuf,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
        timestamp: Option<String>,
        out: PathBuf,
    },
    SealPythonRepoT2Lockbox {
        lockbox_id: String,
        cohorts: CohortCount,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
    },
    ExportPythonRepoT2Tasks {
        population_dir: PathBuf,
        out: PathBuf,
    },
    GradePythonRepoT2Submission {
        submission: PathBuf,
        lockbox_ledger: PathBuf,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
        timestamp: Option<String>,
        out: PathBuf,
    },
    SealNobleNssaT2Lockbox {
        lockbox_id: String,
        cohorts: CohortCount,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
    },
    SealNobleNssaT2OodLockbox {
        lockbox_id: String,
        cohorts: CohortCount,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
    },
    SealNobleNssaT3EpochLockbox {
        lockbox_id: String,
        epoch: EpochIndex,
        cohorts: CohortCount,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
    },
    ExportNobleNssaT2Tasks {
        population_dir: PathBuf,
        out: PathBuf,
    },
    GradeNobleNssaT2Submission {
        submission: PathBuf,
        lockbox_ledger: PathBuf,
        population_dir: PathBuf,
        sealed_dir: PathBuf,
        timestamp: Option<String>,
        out: PathBuf,
    },
}

fn require_arg_value(flag: &str, value: Option<&String>) -> Result<String, String> {
    let Some(val) = value else {
        return Err(format!("missing value for `{flag}`"));
    };
    if val.is_empty() || val.starts_with('-') {
        return Err(format!("invalid value `{val}` for `{flag}`"));
    }
    Ok(val.clone())
}

struct GradeSubmissionArgs {
    submission: PathBuf,
    lockbox_ledger: PathBuf,
    population_dir: PathBuf,
    sealed_dir: PathBuf,
    timestamp: Option<String>,
    out: PathBuf,
}

fn parse_seal_lockbox_args(
    args: &[String],
    default_id: &str,
) -> Result<(String, PathBuf, PathBuf), String> {
    let mut lockbox_id = default_id.to_string();
    let mut population_dir: Option<PathBuf> = None;
    let mut sealed_dir: Option<PathBuf> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--lockbox-id" => {
                lockbox_id = require_arg_value("--lockbox-id", args.get(i + 1))?;
                i += 2;
            }
            "--population-dir" => {
                population_dir = Some(PathBuf::from(require_arg_value(
                    "--population-dir",
                    args.get(i + 1),
                )?));
                i += 2;
            }
            "--sealed-dir" => {
                sealed_dir = Some(PathBuf::from(require_arg_value(
                    "--sealed-dir",
                    args.get(i + 1),
                )?));
                i += 2;
            }
            other => return Err(format!("unexpected argument `{other}`")),
        }
    }
    let population_dir =
        population_dir.unwrap_or_else(|| PathBuf::from(format!("populations/{lockbox_id}")));
    let sealed_dir = sealed_dir.unwrap_or_else(|| PathBuf::from(format!("protected/{lockbox_id}")));
    Ok((lockbox_id, population_dir, sealed_dir))
}

/// Seal-argument parser for cohort-sized lockboxes: strips an optional `--cohorts N`
/// (`4..=32`, default `8`) and delegates the remaining flags to [`parse_seal_lockbox_args`].
fn parse_seal_cohort_lockbox_args(
    args: &[String],
    default_id: &str,
) -> Result<(String, CohortCount, PathBuf, PathBuf), String> {
    let mut cohorts: Option<CohortCount> = None;
    let mut rest: Vec<String> = Vec::with_capacity(args.len());
    let mut i = 0;
    while i < args.len() {
        if i > 0 && args[i] == "--cohorts" {
            if cohorts.is_some() {
                return Err("duplicate `--cohorts`".into());
            }
            cohorts = Some(CohortCount::parse(&require_arg_value(
                "--cohorts",
                args.get(i + 1),
            )?)?);
            i += 2;
        } else {
            rest.push(args[i].clone());
            i += 1;
        }
    }
    let (lockbox_id, population_dir, sealed_dir) = parse_seal_lockbox_args(&rest, default_id)?;
    Ok((
        lockbox_id,
        cohorts.unwrap_or(CohortCount::DEFAULT),
        population_dir,
        sealed_dir,
    ))
}

fn parse_seal_epoch_cohort_lockbox_args(
    args: &[String],
    default_id: &str,
) -> Result<(String, EpochIndex, CohortCount, PathBuf, PathBuf), String> {
    let mut epoch: Option<EpochIndex> = None;
    let mut rest: Vec<String> = Vec::with_capacity(args.len());
    let mut i = 0;
    while i < args.len() {
        if i > 0 && args[i] == "--epoch" {
            if epoch.is_some() {
                return Err("duplicate `--epoch`".into());
            }
            epoch = Some(EpochIndex::parse(&require_arg_value(
                "--epoch",
                args.get(i + 1),
            )?)?);
            i += 2;
        } else {
            rest.push(args[i].clone());
            i += 1;
        }
    }
    let (lockbox_id, cohorts, population_dir, sealed_dir) =
        parse_seal_cohort_lockbox_args(&rest, default_id)?;
    Ok((
        lockbox_id,
        epoch.unwrap_or(EpochIndex::new(0)?),
        cohorts,
        population_dir,
        sealed_dir,
    ))
}

fn parse_export_tasks_args(
    args: &[String],
    cmd: &str,
    default_population_dir: PathBuf,
    allow_out_dir: bool,
    out_hint: &str,
) -> Result<(PathBuf, PathBuf), String> {
    let mut population_dir = default_population_dir;
    let mut out: Option<PathBuf> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--population-dir" => {
                population_dir =
                    PathBuf::from(require_arg_value("--population-dir", args.get(i + 1))?);
                i += 2;
            }
            "--out" => {
                out = Some(PathBuf::from(require_arg_value("--out", args.get(i + 1))?));
                i += 2;
            }
            "--out-dir" if allow_out_dir => {
                out = Some(PathBuf::from(require_arg_value(
                    "--out-dir",
                    args.get(i + 1),
                )?));
                i += 2;
            }
            other => return Err(format!("unexpected argument `{other}`")),
        }
    }
    let out = out.ok_or_else(|| format!("`{cmd}` requires `{out_hint}`"))?;
    Ok((population_dir, out))
}

fn parse_grade_submission_args(
    args: &[String],
    cmd: &str,
    default_population_dir: PathBuf,
    default_sealed_dir: PathBuf,
    allow_out_dir: bool,
    out_hint: &str,
) -> Result<GradeSubmissionArgs, String> {
    let mut submission: Option<PathBuf> = None;
    let mut lockbox_ledger: Option<PathBuf> = None;
    let mut population_dir = default_population_dir;
    let mut sealed_dir = default_sealed_dir;
    let mut timestamp: Option<String> = None;
    let mut out: Option<PathBuf> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--submission" => {
                submission = Some(PathBuf::from(require_arg_value(
                    "--submission",
                    args.get(i + 1),
                )?));
                i += 2;
            }
            "--lockbox-ledger" => {
                lockbox_ledger = Some(PathBuf::from(require_arg_value(
                    "--lockbox-ledger",
                    args.get(i + 1),
                )?));
                i += 2;
            }
            "--population-dir" => {
                population_dir =
                    PathBuf::from(require_arg_value("--population-dir", args.get(i + 1))?);
                i += 2;
            }
            "--sealed-dir" => {
                sealed_dir = PathBuf::from(require_arg_value("--sealed-dir", args.get(i + 1))?);
                i += 2;
            }
            "--timestamp" => {
                timestamp = Some(require_arg_value("--timestamp", args.get(i + 1))?);
                i += 2;
            }
            "--out" => {
                out = Some(PathBuf::from(require_arg_value("--out", args.get(i + 1))?));
                i += 2;
            }
            "--out-dir" if allow_out_dir => {
                out = Some(PathBuf::from(require_arg_value(
                    "--out-dir",
                    args.get(i + 1),
                )?));
                i += 2;
            }
            other => return Err(format!("unexpected argument `{other}`")),
        }
    }
    let submission = submission.ok_or_else(|| format!("`{cmd}` requires `--submission FILE`"))?;
    let lockbox_ledger =
        lockbox_ledger.ok_or_else(|| format!("`{cmd}` requires `--lockbox-ledger FILE`"))?;
    let out = out.ok_or_else(|| format!("`{cmd}` requires `{out_hint}`"))?;
    Ok(GradeSubmissionArgs {
        submission,
        lockbox_ledger,
        population_dir,
        sealed_dir,
        timestamp,
        out,
    })
}

fn parse_pop_and_sealed_args(
    args: &[String],
    default_population_dir: PathBuf,
    default_sealed_dir: PathBuf,
) -> Result<(PathBuf, PathBuf), String> {
    let mut population_dir = default_population_dir;
    let mut sealed_dir = default_sealed_dir;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--population-dir" => {
                population_dir =
                    PathBuf::from(require_arg_value("--population-dir", args.get(i + 1))?);
                i += 2;
            }
            "--sealed-dir" => {
                sealed_dir = PathBuf::from(require_arg_value("--sealed-dir", args.get(i + 1))?);
                i += 2;
            }
            other => return Err(format!("unexpected argument `{other}`")),
        }
    }
    Ok((population_dir, sealed_dir))
}

fn parse(args: &[String]) -> Result<Command, String> {
    let Some(first) = args.first() else {
        return Err("expected a subcommand or `--help`".into());
    };
    if args.len() == 1 && (first == "--help" || first == "-h") {
        return Ok(Command::Help);
    }
    match first.as_str() {
        "benchmark" => match args {
            [_, flag, path] if flag == "--out" && !path.is_empty() && !path.starts_with('-') => {
                Ok(Command::Benchmark(PathBuf::from(path)))
            }
            _ => Err("expected `benchmark --out NEW_DIRECTORY`".into()),
        },
        "qualify-rsi-checker" => {
            let mut population_dir = PathBuf::from(DEFAULT_POPULATION_DIR);
            let mut sealed_dir = PathBuf::from(DEFAULT_SEALED_DIR);
            let mut out: Option<PathBuf> = None;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--population-dir" => {
                        population_dir =
                            PathBuf::from(require_arg_value("--population-dir", args.get(i + 1))?);
                        i += 2;
                    }
                    "--sealed-dir" => {
                        sealed_dir =
                            PathBuf::from(require_arg_value("--sealed-dir", args.get(i + 1))?);
                        i += 2;
                    }
                    "--out" => {
                        out = Some(PathBuf::from(require_arg_value("--out", args.get(i + 1))?));
                        i += 2;
                    }
                    other => return Err(format!("unexpected argument `{other}`")),
                }
            }
            let out = out.ok_or("`qualify-rsi-checker` requires `--out NEW_DIRECTORY`")?;
            Ok(Command::QualifyRsiChecker {
                population_dir,
                sealed_dir,
                out,
            })
        }
        "export-rsi-tasks" => {
            let (population_dir, out) = parse_export_tasks_args(
                args,
                "export-rsi-tasks",
                PathBuf::from(DEFAULT_POPULATION_DIR),
                false,
                "--out NEW_DIRECTORY",
            )?;
            Ok(Command::ExportRsiTasks {
                population_dir,
                out,
            })
        }
        "grade-rsi-submission" => {
            let parsed = parse_grade_submission_args(
                args,
                "grade-rsi-submission",
                PathBuf::from(DEFAULT_POPULATION_DIR),
                PathBuf::from(DEFAULT_SEALED_DIR),
                false,
                "--out NEW_DIRECTORY",
            )?;
            Ok(Command::GradeRsiSubmission {
                submission: parsed.submission,
                lockbox_ledger: parsed.lockbox_ledger,
                population_dir: parsed.population_dir,
                sealed_dir: parsed.sealed_dir,
                timestamp: parsed.timestamp,
                out: parsed.out,
            })
        }
        "compare-consumer-profiles" => {
            let mut corpus_dir = PathBuf::from(DEFAULT_TWO_CONSUMER_DIR);
            let mut timing_out: Option<PathBuf> = None;
            let mut out: Option<PathBuf> = None;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--corpus-dir" => {
                        corpus_dir =
                            PathBuf::from(require_arg_value("--corpus-dir", args.get(i + 1))?);
                        i += 2;
                    }
                    "--timing-out" => {
                        timing_out = Some(PathBuf::from(require_arg_value(
                            "--timing-out",
                            args.get(i + 1),
                        )?));
                        i += 2;
                    }
                    "--out" => {
                        out = Some(PathBuf::from(require_arg_value("--out", args.get(i + 1))?));
                        i += 2;
                    }
                    other => return Err(format!("unexpected argument `{other}`")),
                }
            }
            let out = out.ok_or("`compare-consumer-profiles` requires `--out NEW_DIRECTORY`")?;
            Ok(Command::CompareConsumerProfiles {
                corpus_dir,
                timing_out,
                out,
            })
        }
        "qualify-native-repair" => match args {
            [_, flag, path] if flag == "--out" && !path.is_empty() && !path.starts_with('-') => {
                Ok(Command::QualifyNativeRepair(PathBuf::from(path)))
            }
            _ => Err("expected `qualify-native-repair --out NEW_DIRECTORY`".into()),
        },
        "qualify-swe-serve" => match args {
            [_, flag, path] if flag == "--out" && !path.is_empty() && !path.starts_with('-') => {
                Ok(Command::QualifySweServe(PathBuf::from(path)))
            }
            _ => Err("expected `qualify-swe-serve --out NEW_DIRECTORY`".into()),
        },
        "compare-chronological-observations" => match args {
            [_, flag, path] if flag == "--out" && !path.is_empty() && !path.starts_with('-') => Ok(
                Command::CompareChronologicalObservations(PathBuf::from(path)),
            ),
            _ => Err("expected `compare-chronological-observations --out NEW_DIRECTORY`".into()),
        },
        "qualify-formal-git" => match args {
            [_, flag, path] if flag == "--out" && !path.is_empty() && !path.starts_with('-') => {
                Ok(Command::QualifyFormalGit(PathBuf::from(path)))
            }
            _ => Err("expected `qualify-formal-git --out NEW_DIRECTORY`".into()),
        },
        "compare-web-observations" => match args {
            [_, flag, path] if flag == "--out" && !path.is_empty() && !path.starts_with('-') => {
                Ok(Command::CompareWebObservations(PathBuf::from(path)))
            }
            _ => Err("expected `compare-web-observations --out NEW_DIRECTORY`".into()),
        },
        "qualify-epistemic-foraging" => match args {
            [_, flag, path] if flag == "--out" && !path.is_empty() && !path.starts_with('-') => {
                Ok(Command::QualifyEpistemicForaging(PathBuf::from(path)))
            }
            _ => Err("expected `qualify-epistemic-foraging --out NEW_DIRECTORY`".into()),
        },
        "seal-epistemic-foraging-lockbox" => {
            let (lockbox_id, population_dir, sealed_dir) =
                parse_seal_lockbox_args(args, EPISTEMIC_LOCKBOX_ID)?;
            epistemic_lockbox_spec(&lockbox_id)?;
            Ok(Command::SealEpistemicForagingLockbox {
                lockbox_id,
                population_dir,
                sealed_dir,
            })
        }
        "export-epistemic-foraging-tasks" => {
            let (population_dir, out) = parse_export_tasks_args(
                args,
                "export-epistemic-foraging-tasks",
                PathBuf::from(DEFAULT_EPISTEMIC_POPULATION_DIR),
                true,
                "--out|--out-dir NEW_DIRECTORY",
            )?;
            Ok(Command::ExportEpistemicForagingTasks {
                population_dir,
                out,
            })
        }
        "grade-epistemic-foraging-submission" => {
            let parsed = parse_grade_submission_args(
                args,
                "grade-epistemic-foraging-submission",
                PathBuf::from(DEFAULT_EPISTEMIC_POPULATION_DIR),
                PathBuf::from(DEFAULT_EPISTEMIC_SEALED_DIR),
                true,
                "--out|--out-dir NEW_DIRECTORY",
            )?;
            Ok(Command::GradeEpistemicForagingSubmission {
                submission: parsed.submission,
                lockbox_ledger: parsed.lockbox_ledger,
                population_dir: parsed.population_dir,
                sealed_dir: parsed.sealed_dir,
                timestamp: parsed.timestamp,
                out: parsed.out,
            })
        }
        "serve-epistemic-foraging-oracle" => {
            let (population_dir, sealed_dir) = parse_pop_and_sealed_args(
                args,
                PathBuf::from(DEFAULT_EPISTEMIC_POPULATION_DIR),
                PathBuf::from(DEFAULT_EPISTEMIC_SEALED_DIR),
            )?;
            Ok(Command::ServeEpistemicForagingOracle {
                population_dir,
                sealed_dir,
            })
        }
        "qualify-epistemic-foraging-v2" => match args {
            [_, flag, path]
                if (flag == "--out" || flag == "--out-dir")
                    && !path.is_empty()
                    && !path.starts_with('-') =>
            {
                Ok(Command::QualifyEpistemicForagingV2(PathBuf::from(path)))
            }
            _ => Err("expected `qualify-epistemic-foraging-v2 --out NEW_DIRECTORY`".into()),
        },
        "seal-epistemic-foraging-v2-lockbox" => {
            let (lockbox_id, population_dir, sealed_dir) =
                parse_seal_lockbox_args(args, EPISTEMIC_V2_LOCKBOX_V1_ID)?;
            Ok(Command::SealEpistemicForagingV2Lockbox {
                lockbox_id,
                population_dir,
                sealed_dir,
            })
        }
        "export-epistemic-foraging-v2-tasks" => {
            let (population_dir, out) = parse_export_tasks_args(
                args,
                "export-epistemic-foraging-v2-tasks",
                PathBuf::from(DEFAULT_EPISTEMIC_V2_POPULATION_DIR),
                true,
                "--out|--out-dir NEW_DIRECTORY",
            )?;
            Ok(Command::ExportEpistemicForagingV2Tasks {
                population_dir,
                out,
            })
        }
        "grade-epistemic-foraging-v2-submission" => {
            let parsed = parse_grade_submission_args(
                args,
                "grade-epistemic-foraging-v2-submission",
                PathBuf::from(DEFAULT_EPISTEMIC_V2_POPULATION_DIR),
                PathBuf::from(DEFAULT_EPISTEMIC_V2_SEALED_DIR),
                true,
                "--out|--out-dir NEW_DIRECTORY",
            )?;
            Ok(Command::GradeEpistemicForagingV2Submission {
                submission: parsed.submission,
                lockbox_ledger: parsed.lockbox_ledger,
                population_dir: parsed.population_dir,
                sealed_dir: parsed.sealed_dir,
                timestamp: parsed.timestamp,
                out: parsed.out,
            })
        }
        "serve-epistemic-foraging-v2-oracle" => {
            let (population_dir, sealed_dir) = parse_pop_and_sealed_args(
                args,
                PathBuf::from(DEFAULT_EPISTEMIC_V2_POPULATION_DIR),
                PathBuf::from(DEFAULT_EPISTEMIC_V2_SEALED_DIR),
            )?;
            Ok(Command::ServeEpistemicForagingV2Oracle {
                population_dir,
                sealed_dir,
            })
        }
        "seal-rwkv-walls-lockbox" => {
            let (lockbox_id, population_dir, sealed_dir) =
                parse_seal_lockbox_args(args, RWKV_WALLS_LOCKBOX_ID)?;
            Ok(Command::SealRwkvWallsLockbox {
                lockbox_id,
                population_dir,
                sealed_dir,
            })
        }
        "export-rwkv-walls-tasks" => {
            let (population_dir, out) = parse_export_tasks_args(
                args,
                "export-rwkv-walls-tasks",
                PathBuf::from(format!("populations/{RWKV_WALLS_LOCKBOX_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::ExportRwkvWallsTasks {
                population_dir,
                out,
            })
        }
        "grade-rwkv-walls-submission" => {
            let parsed = parse_grade_submission_args(
                args,
                "grade-rwkv-walls-submission",
                PathBuf::from(format!("populations/{RWKV_WALLS_LOCKBOX_ID}")),
                PathBuf::from(format!("protected/{RWKV_WALLS_LOCKBOX_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::GradeRwkvWallsSubmission {
                submission: parsed.submission,
                lockbox_ledger: parsed.lockbox_ledger,
                population_dir: parsed.population_dir,
                sealed_dir: parsed.sealed_dir,
                timestamp: parsed.timestamp,
                out: parsed.out,
            })
        }
        "seal-tts-gen5-lockbox" => {
            let (lockbox_id, population_dir, sealed_dir) =
                parse_seal_lockbox_args(args, TTS_GEN5_LOCKBOX_ID)?;
            Ok(Command::SealTtsGen5Lockbox {
                lockbox_id,
                population_dir,
                sealed_dir,
            })
        }
        "export-tts-gen5-tasks" => {
            let (population_dir, out) = parse_export_tasks_args(
                args,
                "export-tts-gen5-tasks",
                PathBuf::from(format!("populations/{TTS_GEN5_LOCKBOX_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::ExportTtsGen5Tasks {
                population_dir,
                out,
            })
        }
        "grade-tts-gen5-submission" => {
            let parsed = parse_grade_submission_args(
                args,
                "grade-tts-gen5-submission",
                PathBuf::from(format!("populations/{TTS_GEN5_LOCKBOX_ID}")),
                PathBuf::from(format!("protected/{TTS_GEN5_LOCKBOX_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::GradeTtsGen5Submission {
                submission: parsed.submission,
                lockbox_ledger: parsed.lockbox_ledger,
                population_dir: parsed.population_dir,
                sealed_dir: parsed.sealed_dir,
                timestamp: parsed.timestamp,
                out: parsed.out,
            })
        }
        "seal-zero-chk-sym-lockbox" => {
            let (lockbox_id, population_dir, sealed_dir) =
                parse_seal_lockbox_args(args, ZERO_CHK_SYM_LOCKBOX_ID)?;
            Ok(Command::SealZeroChkSymLockbox {
                lockbox_id,
                population_dir,
                sealed_dir,
            })
        }
        "export-zero-chk-sym-tasks" => {
            let (population_dir, out) = parse_export_tasks_args(
                args,
                "export-zero-chk-sym-tasks",
                PathBuf::from(format!("populations/{ZERO_CHK_SYM_LOCKBOX_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::ExportZeroChkSymTasks {
                population_dir,
                out,
            })
        }
        "grade-zero-chk-sym-submission" => {
            let parsed = parse_grade_submission_args(
                args,
                "grade-zero-chk-sym-submission",
                PathBuf::from(format!("populations/{ZERO_CHK_SYM_LOCKBOX_ID}")),
                PathBuf::from(format!("protected/{ZERO_CHK_SYM_LOCKBOX_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::GradeZeroChkSymSubmission {
                submission: parsed.submission,
                lockbox_ledger: parsed.lockbox_ledger,
                population_dir: parsed.population_dir,
                sealed_dir: parsed.sealed_dir,
                timestamp: parsed.timestamp,
                out: parsed.out,
            })
        }
        "seal-latent-multihop-lockbox" => {
            let (lockbox_id, population_dir, sealed_dir) =
                parse_seal_lockbox_args(args, LATENT_MULTIHOP_LOCKBOX_ID)?;
            Ok(Command::SealLatentMultiHopLockbox {
                lockbox_id,
                population_dir,
                sealed_dir,
            })
        }
        "export-latent-multihop-tasks" => {
            let (population_dir, out) = parse_export_tasks_args(
                args,
                "export-latent-multihop-tasks",
                PathBuf::from(format!("populations/{LATENT_MULTIHOP_LOCKBOX_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::ExportLatentMultiHopTasks {
                population_dir,
                out,
            })
        }
        "grade-latent-multihop-submission" => {
            let parsed = parse_grade_submission_args(
                args,
                "grade-latent-multihop-submission",
                PathBuf::from(format!("populations/{LATENT_MULTIHOP_LOCKBOX_ID}")),
                PathBuf::from(format!("protected/{LATENT_MULTIHOP_LOCKBOX_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::GradeLatentMultiHopSubmission {
                submission: parsed.submission,
                lockbox_ledger: parsed.lockbox_ledger,
                population_dir: parsed.population_dir,
                sealed_dir: parsed.sealed_dir,
                timestamp: parsed.timestamp,
                out: parsed.out,
            })
        }
        "seal-stacked-egglog-rsi-lockbox" => {
            let (lockbox_id, population_dir, sealed_dir) =
                parse_seal_lockbox_args(args, STACKED_EGGLOG_RSI_LOCKBOX_ID)?;
            Ok(Command::SealStackedEgglogRsiLockbox {
                lockbox_id,
                population_dir,
                sealed_dir,
            })
        }
        "export-stacked-egglog-rsi-tasks" => {
            let (population_dir, out) = parse_export_tasks_args(
                args,
                "export-stacked-egglog-rsi-tasks",
                PathBuf::from(format!("populations/{STACKED_EGGLOG_RSI_LOCKBOX_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::ExportStackedEgglogRsiTasks {
                population_dir,
                out,
            })
        }
        "grade-stacked-egglog-rsi-submission" => {
            let parsed = parse_grade_submission_args(
                args,
                "grade-stacked-egglog-rsi-submission",
                PathBuf::from(format!("populations/{STACKED_EGGLOG_RSI_LOCKBOX_ID}")),
                PathBuf::from(format!("protected/{STACKED_EGGLOG_RSI_LOCKBOX_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::GradeStackedEgglogRsiSubmission {
                submission: parsed.submission,
                lockbox_ledger: parsed.lockbox_ledger,
                population_dir: parsed.population_dir,
                sealed_dir: parsed.sealed_dir,
                timestamp: parsed.timestamp,
                out: parsed.out,
            })
        }
        "seal-stacked-egglog-rsi-v2-lockbox" => {
            let (lockbox_id, population_dir, sealed_dir) =
                parse_seal_lockbox_args(args, STACKED_EGGLOG_RSI_LOCKBOX_V2_ID)?;
            Ok(Command::SealStackedEgglogRsiV2Lockbox {
                lockbox_id,
                population_dir,
                sealed_dir,
            })
        }
        "export-stacked-egglog-rsi-v2-tasks" => {
            let (population_dir, out) = parse_export_tasks_args(
                args,
                "export-stacked-egglog-rsi-v2-tasks",
                PathBuf::from(format!("populations/{STACKED_EGGLOG_RSI_LOCKBOX_V2_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::ExportStackedEgglogRsiV2Tasks {
                population_dir,
                out,
            })
        }
        "grade-stacked-egglog-rsi-v2-submission" => {
            let parsed = parse_grade_submission_args(
                args,
                "grade-stacked-egglog-rsi-v2-submission",
                PathBuf::from(format!("populations/{STACKED_EGGLOG_RSI_LOCKBOX_V2_ID}")),
                PathBuf::from(format!("protected/{STACKED_EGGLOG_RSI_LOCKBOX_V2_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::GradeStackedEgglogRsiV2Submission {
                submission: parsed.submission,
                lockbox_ledger: parsed.lockbox_ledger,
                population_dir: parsed.population_dir,
                sealed_dir: parsed.sealed_dir,
                timestamp: parsed.timestamp,
                out: parsed.out,
            })
        }
        "seal-stacked-egglog-rsi-v3-lockbox" => {
            let (lockbox_id, population_dir, sealed_dir) =
                parse_seal_lockbox_args(args, STACKED_EGGLOG_RSI_LOCKBOX_V3_ID)?;
            Ok(Command::SealStackedEgglogRsiV3Lockbox {
                lockbox_id,
                population_dir,
                sealed_dir,
            })
        }
        "export-stacked-egglog-rsi-v3-tasks" => {
            let (population_dir, out) = parse_export_tasks_args(
                args,
                "export-stacked-egglog-rsi-v3-tasks",
                PathBuf::from(format!("populations/{STACKED_EGGLOG_RSI_LOCKBOX_V3_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::ExportStackedEgglogRsiV3Tasks {
                population_dir,
                out,
            })
        }
        "grade-stacked-egglog-rsi-v3-submission" => {
            let parsed = parse_grade_submission_args(
                args,
                "grade-stacked-egglog-rsi-v3-submission",
                PathBuf::from(format!("populations/{STACKED_EGGLOG_RSI_LOCKBOX_V3_ID}")),
                PathBuf::from(format!("protected/{STACKED_EGGLOG_RSI_LOCKBOX_V3_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::GradeStackedEgglogRsiV3Submission {
                submission: parsed.submission,
                lockbox_ledger: parsed.lockbox_ledger,
                population_dir: parsed.population_dir,
                sealed_dir: parsed.sealed_dir,
                timestamp: parsed.timestamp,
                out: parsed.out,
            })
        }
        "seal-noble-lineage-v1-lockbox" => {
            let (lockbox_id, population_dir, sealed_dir) =
                parse_seal_lockbox_args(args, NOBLE_LINEAGE_LOCKBOX_V1_ID)?;
            Ok(Command::SealNobleLineageV1Lockbox {
                lockbox_id,
                population_dir,
                sealed_dir,
            })
        }
        "export-noble-lineage-v1-tasks" => {
            let (population_dir, out) = parse_export_tasks_args(
                args,
                "export-noble-lineage-v1-tasks",
                PathBuf::from(format!("populations/{NOBLE_LINEAGE_LOCKBOX_V1_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::ExportNobleLineageV1Tasks {
                population_dir,
                out,
            })
        }
        "grade-noble-lineage-v1-submission" => {
            let parsed = parse_grade_submission_args(
                args,
                "grade-noble-lineage-v1-submission",
                PathBuf::from(format!("populations/{NOBLE_LINEAGE_LOCKBOX_V1_ID}")),
                PathBuf::from(format!("protected/{NOBLE_LINEAGE_LOCKBOX_V1_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::GradeNobleLineageV1Submission {
                submission: parsed.submission,
                lockbox_ledger: parsed.lockbox_ledger,
                population_dir: parsed.population_dir,
                sealed_dir: parsed.sealed_dir,
                timestamp: parsed.timestamp,
                out: parsed.out,
            })
        }
        "seal-noble-ssa0-lockbox" => {
            let (lockbox_id, population_dir, sealed_dir) =
                parse_seal_lockbox_args(args, NOBLE_SSA0_LOCKBOX_ID)?;
            Ok(Command::SealNobleSsa0Lockbox {
                lockbox_id,
                population_dir,
                sealed_dir,
            })
        }
        "export-noble-ssa0-tasks" => {
            let (population_dir, out) = parse_export_tasks_args(
                args,
                "export-noble-ssa0-tasks",
                PathBuf::from(format!("populations/{NOBLE_SSA0_LOCKBOX_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::ExportNobleSsa0Tasks {
                population_dir,
                out,
            })
        }
        "grade-noble-ssa0-submission" => {
            let parsed = parse_grade_submission_args(
                args,
                "grade-noble-ssa0-submission",
                PathBuf::from(format!("populations/{NOBLE_SSA0_LOCKBOX_ID}")),
                PathBuf::from(format!("protected/{NOBLE_SSA0_LOCKBOX_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::GradeNobleSsa0Submission {
                submission: parsed.submission,
                lockbox_ledger: parsed.lockbox_ledger,
                population_dir: parsed.population_dir,
                sealed_dir: parsed.sealed_dir,
                timestamp: parsed.timestamp,
                out: parsed.out,
            })
        }
        "seal-python-algo-lockbox" => {
            let (lockbox_id, population_dir, sealed_dir) =
                parse_seal_lockbox_args(args, PYTHON_ALGO_LOCKBOX_ID)?;
            Ok(Command::SealPythonAlgoLockbox {
                lockbox_id,
                population_dir,
                sealed_dir,
            })
        }
        "export-python-algo-tasks" => {
            let (population_dir, out) = parse_export_tasks_args(
                args,
                "export-python-algo-tasks",
                PathBuf::from(format!("populations/{PYTHON_ALGO_LOCKBOX_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::ExportPythonAlgoTasks {
                population_dir,
                out,
            })
        }
        "grade-python-algo-submission" => {
            let parsed = parse_grade_submission_args(
                args,
                "grade-python-algo-submission",
                PathBuf::from(format!("populations/{PYTHON_ALGO_LOCKBOX_ID}")),
                PathBuf::from(format!("protected/{PYTHON_ALGO_LOCKBOX_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::GradePythonAlgoSubmission {
                submission: parsed.submission,
                lockbox_ledger: parsed.lockbox_ledger,
                population_dir: parsed.population_dir,
                sealed_dir: parsed.sealed_dir,
                timestamp: parsed.timestamp,
                out: parsed.out,
            })
        }
        "seal-python-algo-t2-lockbox" => {
            let (lockbox_id, cohorts, population_dir, sealed_dir) =
                parse_seal_cohort_lockbox_args(args, PYTHON_ALGO_T2_LOCKBOX_ID)?;
            Ok(Command::SealPythonAlgoT2Lockbox {
                lockbox_id,
                cohorts,
                population_dir,
                sealed_dir,
            })
        }
        "export-python-algo-t2-tasks" => {
            let (population_dir, out) = parse_export_tasks_args(
                args,
                "export-python-algo-t2-tasks",
                PathBuf::from(format!("populations/{PYTHON_ALGO_T2_LOCKBOX_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::ExportPythonAlgoT2Tasks {
                population_dir,
                out,
            })
        }
        "grade-python-algo-t2-submission" => {
            let parsed = parse_grade_submission_args(
                args,
                "grade-python-algo-t2-submission",
                PathBuf::from(format!("populations/{PYTHON_ALGO_T2_LOCKBOX_ID}")),
                PathBuf::from(format!("protected/{PYTHON_ALGO_T2_LOCKBOX_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::GradePythonAlgoT2Submission {
                submission: parsed.submission,
                lockbox_ledger: parsed.lockbox_ledger,
                population_dir: parsed.population_dir,
                sealed_dir: parsed.sealed_dir,
                timestamp: parsed.timestamp,
                out: parsed.out,
            })
        }
        "seal-python-algo-t3-lockbox" => {
            let (lockbox_id, cohorts, population_dir, sealed_dir) =
                parse_seal_cohort_lockbox_args(args, PYTHON_ALGO_T3_LOCKBOX_ID)?;
            Ok(Command::SealPythonAlgoT3Lockbox {
                lockbox_id,
                cohorts,
                population_dir,
                sealed_dir,
            })
        }
        "export-python-algo-t3-tasks" => {
            let (population_dir, out) = parse_export_tasks_args(
                args,
                "export-python-algo-t3-tasks",
                PathBuf::from(format!("populations/{PYTHON_ALGO_T3_LOCKBOX_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::ExportPythonAlgoT3Tasks {
                population_dir,
                out,
            })
        }
        "grade-python-algo-t3-submission" => {
            let parsed = parse_grade_submission_args(
                args,
                "grade-python-algo-t3-submission",
                PathBuf::from(format!("populations/{PYTHON_ALGO_T3_LOCKBOX_ID}")),
                PathBuf::from(format!("protected/{PYTHON_ALGO_T3_LOCKBOX_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::GradePythonAlgoT3Submission {
                submission: parsed.submission,
                lockbox_ledger: parsed.lockbox_ledger,
                population_dir: parsed.population_dir,
                sealed_dir: parsed.sealed_dir,
                timestamp: parsed.timestamp,
                out: parsed.out,
            })
        }
        "seal-python-algo-t4-lockbox" => {
            let (lockbox_id, cohorts, population_dir, sealed_dir) =
                parse_seal_cohort_lockbox_args(args, PYTHON_ALGO_T4_LOCKBOX_ID)?;
            Ok(Command::SealPythonAlgoT4Lockbox {
                lockbox_id,
                cohorts,
                population_dir,
                sealed_dir,
            })
        }
        "export-python-algo-t4-tasks" => {
            let (population_dir, out) = parse_export_tasks_args(
                args,
                "export-python-algo-t4-tasks",
                PathBuf::from(format!("populations/{PYTHON_ALGO_T4_LOCKBOX_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::ExportPythonAlgoT4Tasks {
                population_dir,
                out,
            })
        }
        "grade-python-algo-t4-submission" => {
            let parsed = parse_grade_submission_args(
                args,
                "grade-python-algo-t4-submission",
                PathBuf::from(format!("populations/{PYTHON_ALGO_T4_LOCKBOX_ID}")),
                PathBuf::from(format!("protected/{PYTHON_ALGO_T4_LOCKBOX_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::GradePythonAlgoT4Submission {
                submission: parsed.submission,
                lockbox_ledger: parsed.lockbox_ledger,
                population_dir: parsed.population_dir,
                sealed_dir: parsed.sealed_dir,
                timestamp: parsed.timestamp,
                out: parsed.out,
            })
        }
        "seal-python-repo-t2-lockbox" => {
            let (lockbox_id, cohorts, population_dir, sealed_dir) =
                parse_seal_cohort_lockbox_args(args, PYTHON_REPO_T2_LOCKBOX_ID)?;
            Ok(Command::SealPythonRepoT2Lockbox {
                lockbox_id,
                cohorts,
                population_dir,
                sealed_dir,
            })
        }
        "export-python-repo-t2-tasks" => {
            let (population_dir, out) = parse_export_tasks_args(
                args,
                "export-python-repo-t2-tasks",
                PathBuf::from(format!("populations/{PYTHON_REPO_T2_LOCKBOX_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::ExportPythonRepoT2Tasks {
                population_dir,
                out,
            })
        }
        "grade-python-repo-t2-submission" => {
            let parsed = parse_grade_submission_args(
                args,
                "grade-python-repo-t2-submission",
                PathBuf::from(format!("populations/{PYTHON_REPO_T2_LOCKBOX_ID}")),
                PathBuf::from(format!("protected/{PYTHON_REPO_T2_LOCKBOX_ID}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::GradePythonRepoT2Submission {
                submission: parsed.submission,
                lockbox_ledger: parsed.lockbox_ledger,
                population_dir: parsed.population_dir,
                sealed_dir: parsed.sealed_dir,
                timestamp: parsed.timestamp,
                out: parsed.out,
            })
        }
        "seal-noble-nssa-t2-lockbox" => {
            let (lockbox_id, cohorts, population_dir, sealed_dir) =
                parse_seal_cohort_lockbox_args(args, NOBLE_NSSA_T2_LOCKBOX_ID)?;
            Ok(Command::SealNobleNssaT2Lockbox {
                lockbox_id,
                cohorts,
                population_dir,
                sealed_dir,
            })
        }
        "seal-noble-nssa-t2-ood-lockbox" => {
            let (lockbox_id, cohorts, population_dir, sealed_dir) =
                parse_seal_cohort_lockbox_args(args, NOBLE_NSSA_T2_OOD_LOCKBOX_ID)?;
            Ok(Command::SealNobleNssaT2OodLockbox {
                lockbox_id,
                cohorts,
                population_dir,
                sealed_dir,
            })
        }
        "seal-noble-nssa-t3-epoch-lockbox" => {
            let (lockbox_id, epoch, cohorts, population_dir, sealed_dir) =
                parse_seal_epoch_cohort_lockbox_args(args, NOBLE_NSSA_T3_EPOCH_LOCKBOX_ID)?;
            Ok(Command::SealNobleNssaT3EpochLockbox {
                lockbox_id,
                epoch,
                cohorts,
                population_dir,
                sealed_dir,
            })
        }
        cmd @ ("export-noble-nssa-t2-tasks"
        | "export-noble-nssa-t2-ood-tasks"
        | "export-noble-nssa-t3-epoch-tasks") => {
            let default_id = if cmd == "export-noble-nssa-t3-epoch-tasks" {
                NOBLE_NSSA_T3_EPOCH_LOCKBOX_ID
            } else if cmd == "export-noble-nssa-t2-ood-tasks" {
                NOBLE_NSSA_T2_OOD_LOCKBOX_ID
            } else {
                NOBLE_NSSA_T2_LOCKBOX_ID
            };
            let (population_dir, out) = parse_export_tasks_args(
                args,
                cmd,
                PathBuf::from(format!("populations/{default_id}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::ExportNobleNssaT2Tasks {
                population_dir,
                out,
            })
        }
        cmd @ ("grade-noble-nssa-t2-submission"
        | "grade-noble-nssa-t2-ood-submission"
        | "grade-noble-nssa-t3-epoch-submission") => {
            let default_id = if cmd == "grade-noble-nssa-t3-epoch-submission" {
                NOBLE_NSSA_T3_EPOCH_LOCKBOX_ID
            } else if cmd == "grade-noble-nssa-t2-ood-submission" {
                NOBLE_NSSA_T2_OOD_LOCKBOX_ID
            } else {
                NOBLE_NSSA_T2_LOCKBOX_ID
            };
            let parsed = parse_grade_submission_args(
                args,
                cmd,
                PathBuf::from(format!("populations/{default_id}")),
                PathBuf::from(format!("protected/{default_id}")),
                true,
                "--out|--out-dir NEW_DIR",
            )?;
            Ok(Command::GradeNobleNssaT2Submission {
                submission: parsed.submission,
                lockbox_ledger: parsed.lockbox_ledger,
                population_dir: parsed.population_dir,
                sealed_dir: parsed.sealed_dir,
                timestamp: parsed.timestamp,
                out: parsed.out,
            })
        }
        "lint-prompts" => {
            let mut population_dir: Option<PathBuf> = None;
            let mut out: Option<PathBuf> = None;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--population" | "--population-dir" => {
                        population_dir = Some(PathBuf::from(require_arg_value(
                            args[i].as_str(),
                            args.get(i + 1),
                        )?));
                        i += 2;
                    }
                    "--out" | "--out-dir" => {
                        out = Some(PathBuf::from(require_arg_value(
                            args[i].as_str(),
                            args.get(i + 1),
                        )?));
                        i += 2;
                    }
                    other => return Err(format!("unexpected argument `{other}`")),
                }
            }
            let population_dir =
                population_dir.ok_or("`lint-prompts` requires `--population DIR`")?;
            Ok(Command::LintPrompts {
                population_dir,
                out,
            })
        }
        "audit-lockbox-calibration" => {
            let mut verdict: Option<PathBuf> = None;
            let mut public_tasks: Option<PathBuf> = None;
            let mut lockbox_ledger: Option<PathBuf> = None;
            let mut baseline_arm_override: Option<String> = None;
            let mut rule_kill_arm: Option<String> = None;
            let mut rule_kill_rate: Option<f64> = None;
            let mut baseline_cost: Option<f64> = None;
            let mut reference_cost: Option<f64> = None;
            let mut headroom_ratio: Option<f64> = None;
            let mut min_baseline_rate = DEFAULT_MIN_BASELINE_SOLVE_RATE;
            let mut max_baseline_rate = DEFAULT_MAX_BASELINE_SOLVE_RATE;
            let mut max_rule_kill_rate = DEFAULT_MAX_RULE_KILL_RATE;
            let mut min_headroom = DEFAULT_MIN_HEADROOM_RATIO;
            let mut require_rule_kill = false;
            let mut require_consumed_ledger = false;
            let mut require_headroom = false;
            let mut out: Option<PathBuf> = None;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--verdict" => {
                        verdict = Some(PathBuf::from(require_arg_value(
                            "--verdict",
                            args.get(i + 1),
                        )?));
                        i += 2;
                    }
                    "--public-tasks" => {
                        public_tasks = Some(PathBuf::from(require_arg_value(
                            "--public-tasks",
                            args.get(i + 1),
                        )?));
                        i += 2;
                    }
                    "--lockbox-ledger" => {
                        lockbox_ledger = Some(PathBuf::from(require_arg_value(
                            "--lockbox-ledger",
                            args.get(i + 1),
                        )?));
                        i += 2;
                    }
                    "--baseline-arm" => {
                        baseline_arm_override =
                            Some(require_arg_value("--baseline-arm", args.get(i + 1))?);
                        i += 2;
                    }
                    "--rule-kill-arm" => {
                        rule_kill_arm =
                            Some(require_arg_value("--rule-kill-arm", args.get(i + 1))?);
                        i += 2;
                    }
                    "--rule-kill-rate" => {
                        let raw = require_arg_value("--rule-kill-rate", args.get(i + 1))?;
                        rule_kill_rate = Some(raw.parse::<f64>().map_err(|_| {
                            format!("invalid float `{raw}` for `--rule-kill-rate`")
                        })?);
                        i += 2;
                    }
                    "--baseline-cost" => {
                        let raw = require_arg_value("--baseline-cost", args.get(i + 1))?;
                        baseline_cost =
                            Some(raw.parse::<f64>().map_err(|_| {
                                format!("invalid float `{raw}` for `--baseline-cost`")
                            })?);
                        i += 2;
                    }
                    "--reference-cost" => {
                        let raw = require_arg_value("--reference-cost", args.get(i + 1))?;
                        reference_cost = Some(raw.parse::<f64>().map_err(|_| {
                            format!("invalid float `{raw}` for `--reference-cost`")
                        })?);
                        i += 2;
                    }
                    "--headroom-ratio" => {
                        let raw = require_arg_value("--headroom-ratio", args.get(i + 1))?;
                        headroom_ratio = Some(raw.parse::<f64>().map_err(|_| {
                            format!("invalid float `{raw}` for `--headroom-ratio`")
                        })?);
                        i += 2;
                    }
                    "--min-baseline-rate" => {
                        let raw = require_arg_value("--min-baseline-rate", args.get(i + 1))?;
                        min_baseline_rate = raw.parse::<f64>().map_err(|_| {
                            format!("invalid float `{raw}` for `--min-baseline-rate`")
                        })?;
                        i += 2;
                    }
                    "--max-baseline-rate" => {
                        let raw = require_arg_value("--max-baseline-rate", args.get(i + 1))?;
                        max_baseline_rate = raw.parse::<f64>().map_err(|_| {
                            format!("invalid float `{raw}` for `--max-baseline-rate`")
                        })?;
                        i += 2;
                    }
                    "--max-rule-kill-rate" => {
                        let raw = require_arg_value("--max-rule-kill-rate", args.get(i + 1))?;
                        max_rule_kill_rate = raw.parse::<f64>().map_err(|_| {
                            format!("invalid float `{raw}` for `--max-rule-kill-rate`")
                        })?;
                        i += 2;
                    }
                    "--min-headroom" => {
                        let raw = require_arg_value("--min-headroom", args.get(i + 1))?;
                        min_headroom = raw
                            .parse::<f64>()
                            .map_err(|_| format!("invalid float `{raw}` for `--min-headroom`"))?;
                        i += 2;
                    }
                    "--require-rule-kill" => {
                        require_rule_kill = true;
                        i += 1;
                    }
                    "--require-consumed-ledger" => {
                        require_consumed_ledger = true;
                        i += 1;
                    }
                    "--require-headroom" => {
                        require_headroom = true;
                        i += 1;
                    }
                    "--out" | "--out-dir" => {
                        out = Some(PathBuf::from(require_arg_value(
                            args[i].as_str(),
                            args.get(i + 1),
                        )?));
                        i += 2;
                    }
                    other => return Err(format!("unexpected argument `{other}`")),
                }
            }
            let verdict = verdict.ok_or("`audit-lockbox-calibration` requires `--verdict FILE`")?;
            let rule_kill_input = match (rule_kill_arm, rule_kill_rate) {
                (Some(_), Some(_)) => {
                    return Err(
                        "`--rule-kill-arm` and `--rule-kill-rate` are mutually exclusive".into(),
                    );
                }
                (Some(arm), None) => RuleKillInput::ArmId(arm),
                (None, Some(rate)) => RuleKillInput::ExplicitRate(rate),
                (None, None) => RuleKillInput::AutoDetect,
            };
            let headroom_input = match (headroom_ratio, baseline_cost, reference_cost) {
                (Some(_), Some(_), _) | (Some(_), _, Some(_)) => {
                    return Err(
                        "`--headroom-ratio` is mutually exclusive with `--baseline-cost`/`--reference-cost`"
                            .into(),
                    );
                }
                (Some(ratio), None, None) => HeadroomInput::ExplicitRatio(ratio),
                (None, Some(b), Some(r)) => HeadroomInput::CostPair {
                    baseline_cost: b,
                    reference_cost: r,
                },
                (None, Some(_), None) | (None, None, Some(_)) => {
                    return Err(
                        "`--baseline-cost` and `--reference-cost` must be provided together".into(),
                    );
                }
                (None, None, None) => HeadroomInput::AutoDetect,
            };
            let thresholds = CalibrationThresholds::new(
                min_baseline_rate,
                max_baseline_rate,
                max_rule_kill_rate,
                min_headroom,
            )?;
            Ok(Command::AuditLockboxCalibration {
                verdict,
                public_tasks,
                lockbox_ledger,
                request: CalibrationAuditRequest {
                    baseline_arm_override,
                    rule_kill_input,
                    headroom_input,
                    thresholds,
                    require_rule_kill,
                    require_consumed_ledger,
                    require_headroom,
                },
                out,
            })
        }
        other => Err(format!("unknown subcommand `{other}`")),
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    let command = match parse(&args) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{error}\n\n{HELP}");
            return ExitCode::from(2);
        }
    };
    let result = match command {
        Command::Help => {
            print!("{HELP}");
            return ExitCode::SUCCESS;
        }
        Command::Benchmark(path) => benchmark(&path),
        Command::QualifyRsiChecker {
            population_dir,
            sealed_dir,
            out,
        } => run_qualify_rsi_checker(&population_dir, &sealed_dir, &out),
        Command::ExportRsiTasks {
            population_dir,
            out,
        } => run_export_rsi_tasks(&population_dir, &out),
        Command::GradeRsiSubmission {
            submission,
            lockbox_ledger,
            population_dir,
            sealed_dir,
            timestamp,
            out,
        } => run_grade_rsi_submission(
            &submission,
            &lockbox_ledger,
            &population_dir,
            &sealed_dir,
            timestamp.as_deref(),
            &out,
        ),
        Command::CompareConsumerProfiles {
            corpus_dir,
            timing_out,
            out,
        } => run_compare_consumer_profiles(&corpus_dir, timing_out.as_deref(), &out),
        Command::QualifyNativeRepair(out) => run_qualify_native_repair(&out),
        Command::QualifySweServe(out) => run_qualify_swe_serve(&out),
        Command::CompareChronologicalObservations(out) => {
            run_compare_chronological_observations(&out)
        }
        Command::QualifyFormalGit(out) => run_qualify_formal_git(&out),
        Command::CompareWebObservations(out) => run_compare_web_observations(&out),
        Command::QualifyEpistemicForaging(out) => run_qualify_epistemic_foraging(&out),
        Command::SealEpistemicForagingLockbox {
            lockbox_id,
            population_dir,
            sealed_dir,
        } => run_seal_epistemic_foraging_lockbox(&lockbox_id, &population_dir, &sealed_dir),
        Command::ExportEpistemicForagingTasks {
            population_dir,
            out,
        } => run_export_epistemic_foraging_tasks(&population_dir, &out),
        Command::GradeEpistemicForagingSubmission {
            submission,
            lockbox_ledger,
            population_dir,
            sealed_dir,
            timestamp,
            out,
        } => run_grade_epistemic_foraging_submission(
            &submission,
            &lockbox_ledger,
            &population_dir,
            &sealed_dir,
            timestamp.as_deref(),
            &out,
        ),
        Command::ServeEpistemicForagingOracle {
            population_dir,
            sealed_dir,
        } => run_serve_epistemic_foraging_oracle(&population_dir, &sealed_dir),
        Command::QualifyEpistemicForagingV2(out) => run_qualify_epistemic_foraging_v2(&out),
        Command::SealEpistemicForagingV2Lockbox {
            lockbox_id,
            population_dir,
            sealed_dir,
        } => run_seal_epistemic_foraging_v2_lockbox(&lockbox_id, &population_dir, &sealed_dir),
        Command::ExportEpistemicForagingV2Tasks {
            population_dir,
            out,
        } => run_export_epistemic_foraging_v2_tasks(&population_dir, &out),
        Command::GradeEpistemicForagingV2Submission {
            submission,
            lockbox_ledger,
            population_dir,
            sealed_dir,
            timestamp,
            out,
        } => run_grade_epistemic_foraging_v2_submission(
            &submission,
            &lockbox_ledger,
            &population_dir,
            &sealed_dir,
            timestamp.as_deref(),
            &out,
        ),
        Command::ServeEpistemicForagingV2Oracle {
            population_dir,
            sealed_dir,
        } => run_serve_epistemic_foraging_v2_oracle(&population_dir, &sealed_dir),
        Command::SealRwkvWallsLockbox {
            lockbox_id,
            population_dir,
            sealed_dir,
        } => run_seal_rwkv_walls_lockbox(&lockbox_id, &population_dir, &sealed_dir),
        Command::ExportRwkvWallsTasks {
            population_dir,
            out,
        } => run_export_rwkv_walls_tasks(&population_dir, &out),
        Command::GradeRwkvWallsSubmission {
            submission,
            lockbox_ledger,
            population_dir,
            sealed_dir,
            timestamp,
            out,
        } => run_grade_rwkv_walls_submission(
            &submission,
            &lockbox_ledger,
            &population_dir,
            &sealed_dir,
            timestamp.as_deref(),
            &out,
        ),
        Command::SealTtsGen5Lockbox {
            lockbox_id,
            population_dir,
            sealed_dir,
        } => run_seal_tts_gen5_lockbox(&lockbox_id, &population_dir, &sealed_dir),
        Command::ExportTtsGen5Tasks {
            population_dir,
            out,
        } => run_export_tts_gen5_tasks(&population_dir, &out),
        Command::GradeTtsGen5Submission {
            submission,
            lockbox_ledger,
            population_dir,
            sealed_dir,
            timestamp,
            out,
        } => run_grade_tts_gen5_submission(
            &submission,
            &lockbox_ledger,
            &population_dir,
            &sealed_dir,
            timestamp.as_deref(),
            &out,
        ),
        Command::SealZeroChkSymLockbox {
            lockbox_id,
            population_dir,
            sealed_dir,
        } => run_seal_zero_chk_sym_lockbox(&lockbox_id, &population_dir, &sealed_dir),
        Command::ExportZeroChkSymTasks {
            population_dir,
            out,
        } => run_export_zero_chk_sym_tasks(&population_dir, &out),
        Command::GradeZeroChkSymSubmission {
            submission,
            lockbox_ledger,
            population_dir,
            sealed_dir,
            timestamp,
            out,
        } => run_grade_zero_chk_sym_submission(
            &submission,
            &lockbox_ledger,
            &population_dir,
            &sealed_dir,
            timestamp.as_deref(),
            &out,
        ),
        Command::SealLatentMultiHopLockbox {
            lockbox_id,
            population_dir,
            sealed_dir,
        } => run_seal_latent_multihop_lockbox(&lockbox_id, &population_dir, &sealed_dir),
        Command::ExportLatentMultiHopTasks {
            population_dir,
            out,
        } => run_export_latent_multihop_tasks(&population_dir, &out),
        Command::GradeLatentMultiHopSubmission {
            submission,
            lockbox_ledger,
            population_dir,
            sealed_dir,
            timestamp,
            out,
        } => run_grade_latent_multihop_submission(
            &submission,
            &lockbox_ledger,
            &population_dir,
            &sealed_dir,
            timestamp.as_deref(),
            &out,
        ),
        Command::SealStackedEgglogRsiLockbox {
            lockbox_id,
            population_dir,
            sealed_dir,
        } => run_seal_stacked_egglog_rsi_lockbox(&lockbox_id, &population_dir, &sealed_dir),
        Command::ExportStackedEgglogRsiTasks {
            population_dir,
            out,
        } => run_export_stacked_egglog_rsi_tasks(&population_dir, &out),
        Command::GradeStackedEgglogRsiSubmission {
            submission,
            lockbox_ledger,
            population_dir,
            sealed_dir,
            timestamp,
            out,
        } => run_grade_stacked_egglog_rsi_submission(
            &submission,
            &lockbox_ledger,
            &population_dir,
            &sealed_dir,
            timestamp.as_deref(),
            &out,
        ),
        Command::SealStackedEgglogRsiV2Lockbox {
            lockbox_id,
            population_dir,
            sealed_dir,
        } => run_seal_stacked_egglog_rsi_v2_lockbox(&lockbox_id, &population_dir, &sealed_dir),
        Command::ExportStackedEgglogRsiV2Tasks {
            population_dir,
            out,
        } => run_export_stacked_egglog_rsi_v2_tasks(&population_dir, &out),
        Command::GradeStackedEgglogRsiV2Submission {
            submission,
            lockbox_ledger,
            population_dir,
            sealed_dir,
            timestamp,
            out,
        } => run_grade_stacked_egglog_rsi_v2_submission(
            &submission,
            &lockbox_ledger,
            &population_dir,
            &sealed_dir,
            timestamp.as_deref(),
            &out,
        ),
        Command::SealStackedEgglogRsiV3Lockbox {
            lockbox_id,
            population_dir,
            sealed_dir,
        } => run_seal_stacked_egglog_rsi_v3_lockbox(&lockbox_id, &population_dir, &sealed_dir),
        Command::ExportStackedEgglogRsiV3Tasks {
            population_dir,
            out,
        } => run_export_stacked_egglog_rsi_v3_tasks(&population_dir, &out),
        Command::GradeStackedEgglogRsiV3Submission {
            submission,
            lockbox_ledger,
            population_dir,
            sealed_dir,
            timestamp,
            out,
        } => run_grade_stacked_egglog_rsi_v3_submission(
            &submission,
            &lockbox_ledger,
            &population_dir,
            &sealed_dir,
            timestamp.as_deref(),
            &out,
        ),
        Command::SealNobleLineageV1Lockbox {
            lockbox_id,
            population_dir,
            sealed_dir,
        } => run_seal_noble_lineage_v1_lockbox(&lockbox_id, &population_dir, &sealed_dir),
        Command::ExportNobleLineageV1Tasks {
            population_dir,
            out,
        } => run_export_noble_lineage_v1_tasks(&population_dir, &out),
        Command::GradeNobleLineageV1Submission {
            submission,
            lockbox_ledger,
            population_dir,
            sealed_dir,
            timestamp,
            out,
        } => run_grade_noble_lineage_v1_submission(
            &submission,
            &lockbox_ledger,
            &population_dir,
            &sealed_dir,
            timestamp.as_deref(),
            &out,
        ),
        Command::SealNobleSsa0Lockbox {
            lockbox_id,
            population_dir,
            sealed_dir,
        } => run_seal_noble_ssa0_lockbox(&lockbox_id, &population_dir, &sealed_dir),
        Command::ExportNobleSsa0Tasks {
            population_dir,
            out,
        } => run_export_noble_ssa0_tasks(&population_dir, &out),
        Command::GradeNobleSsa0Submission {
            submission,
            lockbox_ledger,
            population_dir,
            sealed_dir,
            timestamp,
            out,
        } => run_grade_noble_ssa0_submission(
            &submission,
            &lockbox_ledger,
            &population_dir,
            &sealed_dir,
            timestamp.as_deref(),
            &out,
        ),
        Command::SealPythonAlgoLockbox {
            lockbox_id,
            population_dir,
            sealed_dir,
        } => run_seal_python_algo_lockbox(&lockbox_id, &population_dir, &sealed_dir),
        Command::ExportPythonAlgoTasks {
            population_dir,
            out,
        } => run_export_python_algo_tasks(&population_dir, &out),
        Command::GradePythonAlgoSubmission {
            submission,
            lockbox_ledger,
            population_dir,
            sealed_dir,
            timestamp,
            out,
        } => run_grade_python_algo_submission(
            &submission,
            &lockbox_ledger,
            &population_dir,
            &sealed_dir,
            timestamp.as_deref(),
            &out,
        ),
        Command::SealPythonAlgoT2Lockbox {
            lockbox_id,
            cohorts,
            population_dir,
            sealed_dir,
        } => generate_python_algo_t2_lockbox_with_cohorts(&lockbox_id, cohorts).and_then(|gen| {
            run_seal_python_algo_tiered_lockbox(&gen, &population_dir, &sealed_dir)
        }),
        Command::ExportPythonAlgoT2Tasks {
            population_dir,
            out,
        } => run_export_python_algo_tiered_tasks(&PYTHON_ALGO_T2_SCHEMAS, &population_dir, &out),
        Command::GradePythonAlgoT2Submission {
            submission,
            lockbox_ledger,
            population_dir,
            sealed_dir,
            timestamp,
            out,
        } => run_grade_python_algo_tiered_submission(
            &PYTHON_ALGO_T2_SCHEMAS,
            &GradeSubmissionArgs {
                submission,
                lockbox_ledger,
                population_dir,
                sealed_dir,
                timestamp,
                out,
            },
        ),
        Command::SealPythonAlgoT3Lockbox {
            lockbox_id,
            cohorts,
            population_dir,
            sealed_dir,
        } => generate_python_algo_t3_lockbox_with_cohorts(&lockbox_id, cohorts).and_then(|gen| {
            run_seal_python_algo_tiered_lockbox(&gen, &population_dir, &sealed_dir)
        }),
        Command::ExportPythonAlgoT3Tasks {
            population_dir,
            out,
        } => run_export_python_algo_tiered_tasks(&PYTHON_ALGO_T3_SCHEMAS, &population_dir, &out),
        Command::GradePythonAlgoT3Submission {
            submission,
            lockbox_ledger,
            population_dir,
            sealed_dir,
            timestamp,
            out,
        } => run_grade_python_algo_tiered_submission(
            &PYTHON_ALGO_T3_SCHEMAS,
            &GradeSubmissionArgs {
                submission,
                lockbox_ledger,
                population_dir,
                sealed_dir,
                timestamp,
                out,
            },
        ),
        Command::SealPythonAlgoT4Lockbox {
            lockbox_id,
            cohorts,
            population_dir,
            sealed_dir,
        } => generate_python_algo_t4_lockbox_with_cohorts(&lockbox_id, cohorts).and_then(|gen| {
            run_seal_python_algo_tiered_lockbox(&gen, &population_dir, &sealed_dir)
        }),
        Command::ExportPythonAlgoT4Tasks {
            population_dir,
            out,
        } => run_export_python_algo_tiered_tasks(&PYTHON_ALGO_T4_SCHEMAS, &population_dir, &out),
        Command::GradePythonAlgoT4Submission {
            submission,
            lockbox_ledger,
            population_dir,
            sealed_dir,
            timestamp,
            out,
        } => run_grade_python_algo_tiered_submission(
            &PYTHON_ALGO_T4_SCHEMAS,
            &GradeSubmissionArgs {
                submission,
                lockbox_ledger,
                population_dir,
                sealed_dir,
                timestamp,
                out,
            },
        ),
        Command::SealPythonRepoT2Lockbox {
            lockbox_id,
            cohorts,
            population_dir,
            sealed_dir,
        } => generate_python_repo_t2_lockbox_with_cohorts(&lockbox_id, cohorts)
            .and_then(|gen| run_seal_python_repo_t2_lockbox(&gen, &population_dir, &sealed_dir)),
        Command::ExportPythonRepoT2Tasks {
            population_dir,
            out,
        } => run_export_python_repo_t2_tasks(&population_dir, &out),
        Command::GradePythonRepoT2Submission {
            submission,
            lockbox_ledger,
            population_dir,
            sealed_dir,
            timestamp,
            out,
        } => run_grade_python_repo_t2_submission(&GradeSubmissionArgs {
            submission,
            lockbox_ledger,
            population_dir,
            sealed_dir,
            timestamp,
            out,
        }),
        Command::SealNobleNssaT2Lockbox {
            lockbox_id,
            cohorts,
            population_dir,
            sealed_dir,
        } => generate_noble_nssa_t2_lockbox_with_cohorts(&lockbox_id, cohorts).and_then(|gen| {
            run_seal_noble_nssa_t2_lockbox(&gen, &population_dir, &sealed_dir)
        }),
        Command::SealNobleNssaT2OodLockbox {
            lockbox_id,
            cohorts,
            population_dir,
            sealed_dir,
        } => generate_noble_nssa_t2_ood_lockbox_with_cohorts(&lockbox_id, cohorts).and_then(|gen| {
            run_seal_noble_nssa_t2_lockbox(&gen, &population_dir, &sealed_dir)
        }),
        Command::SealNobleNssaT3EpochLockbox {
            lockbox_id,
            epoch,
            cohorts,
            population_dir,
            sealed_dir,
        } => generate_noble_nssa_t3_epoch_lockbox(&lockbox_id, epoch, cohorts).and_then(|gen| {
            run_seal_noble_nssa_t2_lockbox(&gen, &population_dir, &sealed_dir)
        }),
        Command::ExportNobleNssaT2Tasks {
            population_dir,
            out,
        } => run_export_noble_nssa_t2_tasks(&population_dir, &out),
        Command::GradeNobleNssaT2Submission {
            submission,
            lockbox_ledger,
            population_dir,
            sealed_dir,
            timestamp,
            out,
        } => run_grade_noble_nssa_t2_submission(&GradeSubmissionArgs {
            submission,
            lockbox_ledger,
            population_dir,
            sealed_dir,
            timestamp,
            out,
        }),
        Command::LintPrompts {
            population_dir,
            out,
        } => match run_lint_prompts(&population_dir, out.as_deref()) {
            Ok((passed, output)) => {
                print!("{output}");
                return if passed {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::from(1)
                };
            }
            Err(error) => Err(error),
        },
        Command::AuditLockboxCalibration {
            verdict,
            public_tasks,
            lockbox_ledger,
            request,
            out,
        } => match run_audit_lockbox_calibration(
            &verdict,
            public_tasks.as_deref(),
            lockbox_ledger.as_deref(),
            &request,
            out.as_deref(),
        ) {
            Ok((ready, output)) => {
                print!("{output}");
                return if ready {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::from(1)
                };
            }
            Err(error) => Err(error),
        },
    };
    match result {
        Ok(summary) => {
            print!("{summary}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("environment-lab: {error}");
            ExitCode::FAILURE
        }
    }
}

fn read_file_bounded(path: &Path, max_bytes: usize) -> Result<Vec<u8>, String> {
    let meta =
        fs::metadata(path).map_err(|e| format!("cannot stat input {}: {e}", path.display()))?;
    if meta.len() > max_bytes as u64 {
        return Err(format!(
            "input {} size {} exceeds limit {max_bytes}",
            path.display(),
            meta.len()
        ));
    }
    fs::read(path).map_err(|e| format!("cannot read input {}: {e}", path.display()))
}

fn publish_fresh_dir(path: &Path, files: &[(&str, &[u8])]) -> Result<(), String> {
    fs::create_dir(path).map_err(|error| {
        format!(
            "cannot create new output directory {}: {error}",
            path.display()
        )
    })?;
    for (name, content) in files {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path.join(name))
            .map_err(|error| format!("incomplete output at {}: {error}", path.display()))?;
        file.write_all(content)
            .map_err(|error| format!("incomplete output at {}: {error}", path.display()))?;
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path.join("COMPLETE"))
        .map_err(|error| format!("incomplete output at {}: {error}", path.display()))?;
    Ok(())
}

fn write_ledger_atomic(ledger_path: &Path, content: &[u8]) -> Result<(), String> {
    let parent = ledger_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    if !parent.is_dir() {
        return Err(format!(
            "lockbox ledger parent directory does not exist: {}",
            parent.display()
        ));
    }
    let file_name = ledger_path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("lockbox ledger path must have a valid file name")?;
    let tmp = parent.join(format!(".{file_name}.tmp.{}", std::process::id()));
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(|e| format!("cannot stage lockbox ledger {}: {e}", tmp.display()))?;
    if let Err(e) = f.write_all(content).and_then(|()| f.sync_all()) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("cannot write lockbox ledger: {e}"));
    }
    drop(f);
    fs::rename(&tmp, ledger_path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!(
            "cannot commit lockbox ledger {}: {e}",
            ledger_path.display()
        )
    })
}

fn utc_now_rfc3339() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;
    let second = rem % 60;
    // Howard Hinnant's civil_from_days algorithm (UTC proleptic Gregorian calendar).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

// --------------------------------------------------------------------------- RSI Subcommands

fn run_qualify_rsi_checker(
    population_dir: &Path,
    sealed_dir: &Path,
    out: &Path,
) -> Result<String, String> {
    let limits = ParseLimits::default();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = parse_manifest(&manifest_bytes, limits)?;
    let eff_limits = manifest.effective_limits.parse_limits();
    let public_bytes = read_file_bounded(
        &population_dir.join("public_tasks.json"),
        eff_limits.max_bytes,
    )?;
    let sealed_bytes = read_file_bounded(
        &sealed_dir.join("sealed_contracts.json"),
        eff_limits.max_bytes,
    )?;
    let ref_bytes = read_file_bounded(
        &sealed_dir.join("reference_traces.json"),
        eff_limits.max_bytes,
    )?;

    let sealed = parse_sealed_contracts(&sealed_bytes, eff_limits)?;
    let traces = parse_reference_traces(&ref_bytes, eff_limits)?;
    let report = qualify_rsi_checker(
        &manifest,
        &public_bytes,
        &sealed_bytes,
        &sealed,
        &ref_bytes,
        &traces,
    )?;

    let qual_json = to_pretty_string(&report.to_json());
    let receipt_json = to_pretty_string(&report.receipt.to_json());
    let summary = qualification_summary_markdown(&manifest, &report);

    publish_fresh_dir(
        out,
        &[
            ("qualification.json", qual_json.as_bytes()),
            ("receipt.json", receipt_json.as_bytes()),
            ("summary.md", summary.as_bytes()),
        ],
    )?;
    if !report.passed {
        return Err("RSI checker qualification failed one or more controls or mutants".into());
    }
    Ok(summary)
}

fn run_export_rsi_tasks(population_dir: &Path, out: &Path) -> Result<String, String> {
    let limits = ParseLimits::default();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = parse_manifest(&manifest_bytes, limits)?;
    let eff_limits = manifest.effective_limits.parse_limits();
    let public_bytes = read_file_bounded(
        &population_dir.join("public_tasks.json"),
        eff_limits.max_bytes,
    )?;
    let exported_count = verify_public_tasks_zero_leak(&public_bytes, &manifest)?;
    let receipt_json = to_pretty_string(&build_export_receipt(&manifest, exported_count));
    let summary = format!(
        "# Environment Lab RSI protected task export\n\n\
         - Population: `{}` (`{}`)\n\
         - Pinned RSI Lab revision: `{} @ {}` (`{}`)\n\
         - Cohorts: `{} x {} = {}` episodes (50/50 `remote_needed`/`local_needed`)\n\
         - Public tasks SHA-256: `{}`\n\
         - Sealed contracts SHA-256 (withheld): `{}`\n\
         - Disclosure boundary: every exported task has `expected: {{}}`; zero ground-truth answers or checker internals exported.\n",
        manifest.population_id,
        manifest.split_class,
        manifest.producer_repo,
        manifest.producer_commit,
        manifest.generator_version,
        manifest.cohort_count,
        manifest.episodes_per_cohort,
        exported_count,
        manifest.public_tasks_sha256,
        manifest.sealed_contracts_sha256,
    );
    publish_fresh_dir(
        out,
        &[
            ("tasks.json", &public_bytes),
            ("export-receipt.json", receipt_json.as_bytes()),
            ("summary.md", summary.as_bytes()),
        ],
    )?;
    Ok(summary)
}

fn run_grade_rsi_submission(
    submission_path: &Path,
    lockbox_ledger_path: &Path,
    population_dir: &Path,
    sealed_dir: &Path,
    timestamp_override: Option<&str>,
    out: &Path,
) -> Result<String, String> {
    let limits = ParseLimits::default();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = parse_manifest(&manifest_bytes, limits)?;
    let eff_limits = manifest.effective_limits.parse_limits();
    let public_bytes = read_file_bounded(
        &population_dir.join("public_tasks.json"),
        eff_limits.max_bytes,
    )?;
    let sealed_bytes = read_file_bounded(
        &sealed_dir.join("sealed_contracts.json"),
        eff_limits.max_bytes,
    )?;
    let sealed = parse_sealed_contracts(&sealed_bytes, eff_limits)?;
    verify_population_integrity(&manifest, &public_bytes, &sealed_bytes, &sealed, None)?;

    let ledger = if lockbox_ledger_path.exists() {
        let ledger_bytes = read_file_bounded(lockbox_ledger_path, eff_limits.max_bytes)?;
        LockboxLedger::from_json_bytes(&ledger_bytes, eff_limits)?
    } else {
        LockboxLedger::default()
    };

    let sub_bytes = read_file_bounded(submission_path, eff_limits.max_bytes)?;
    let sub_sha = sha256_hex(&sub_bytes);
    let submission = parse_submission(&sub_bytes, eff_limits)?;
    let consumed_at = timestamp_override
        .map(ToString::to_string)
        .unwrap_or_else(utc_now_rfc3339);

    let bundle = grade_lockbox_submission(
        &manifest,
        &sealed,
        &submission,
        &sub_sha,
        &ledger,
        &consumed_at,
    )?;

    let verdict_json = to_pretty_string(&bundle.aggregate_verdict_json);
    let receipt_json = to_pretty_string(&bundle.receipt.to_json());
    let ledger_json = to_pretty_string(&bundle.updated_ledger.to_json());
    let summary = grade_summary_markdown(&manifest, &bundle);

    // Create fresh output dir empty first (so an existing --out fails before touching the ledger),
    // commit the single-use ledger atomically (cleaning up the empty dir on failure), and ONLY AFTER
    // the ledger commit succeeds write the aggregate verdict artifacts and COMPLETE marker.
    fs::create_dir(out).map_err(|error| {
        format!(
            "cannot create new output directory {}: {error}",
            out.display()
        )
    })?;
    if let Err(error) = write_ledger_atomic(lockbox_ledger_path, ledger_json.as_bytes()) {
        let _ = fs::remove_dir(out);
        return Err(error);
    }
    for (name, content) in [
        ("aggregate_verdict.json", verdict_json.as_bytes()),
        ("receipt.json", receipt_json.as_bytes()),
        ("summary.md", summary.as_bytes()),
    ] {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(out.join(name))
            .map_err(|error| format!("incomplete output at {}: {error}", out.display()))?;
        file.write_all(content)
            .map_err(|error| format!("incomplete output at {}: {error}", out.display()))?;
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out.join("COMPLETE"))
        .map_err(|error| format!("incomplete output at {}: {error}", out.display()))?;
    Ok(summary)
}

fn qualification_summary_markdown(
    manifest: &PopulationManifest,
    report: &QualificationReport,
) -> String {
    let mut text = String::new();
    writeln!(
        text,
        "# Environment Lab RSI Independent Checker Qualification\n"
    )
    .expect("String write");
    writeln!(
        text,
        "- Overall status: **{}**",
        if report.passed { "PASSED" } else { "FAILED" }
    )
    .expect("String write");
    writeln!(
        text,
        "- Population: `{}` (`{} x {} = {}` episodes, `0` overlap vs. `{}` excluded normalized parents)",
        manifest.population_id,
        manifest.cohort_count,
        manifest.episodes_per_cohort,
        manifest.total_episodes,
        manifest.total_excluded_normalized_parents
    )
    .expect("String write");
    writeln!(
        text,
        "- Pinned RSI Lab revision: `{} @ {}` (`{}`)",
        manifest.producer_repo, manifest.producer_commit, manifest.generator_version
    )
    .expect("String write");
    writeln!(
        text,
        "- Effective limits: `timeout_ms={}`, `budget={}`, `max_events={}`, `max_depth={}`, `max_payload_bytes={}`\n",
        manifest.effective_limits.timeout_ms,
        manifest.effective_limits.budget,
        manifest.effective_limits.max_events,
        manifest.effective_limits.max_depth,
        manifest.effective_limits.max_payload_bytes
    )
    .expect("String write");

    writeln!(
        text,
        "## Clean Reference Policy Verification\n\n\
         | Reference policy | Multi accepted/planned | Multi agreement | Multi FA/FR | Solo accepted/planned | Solo agreement | Solo FA/FR |\n\
         | --- | --- | --- | --- | --- | --- | --- |"
    )
    .expect("String write");
    for r in [
        &report.rules_reference,
        &report.always_prefer_request_reference,
    ] {
        writeln!(
            text,
            "| `{}` | {}/{} | {}/{} | {}/{} | {}/{} | {}/{} | {}/{} |",
            r.policy_id,
            r.multi_accepted,
            r.multi_planned,
            r.multi_agreements,
            r.multi_planned,
            r.multi_false_accepts,
            r.multi_false_rejects,
            r.solo_accepted,
            r.solo_planned,
            r.solo_agreements,
            r.solo_planned,
            r.solo_false_accepts,
            r.solo_false_rejects,
        )
        .expect("String write");
    }

    writeln!(
        text,
        "\n## Adversarial & Boundary Controls ({}/{})\n\n\
         | Control | Category | Status | Detail |\n\
         | --- | --- | --- | --- |",
        report.controls.iter().filter(|c| c.passed).count(),
        report.controls.len()
    )
    .expect("String write");
    for c in &report.controls {
        writeln!(
            text,
            "| `{}` | `{}` | {} | {} |",
            c.id,
            c.category,
            if c.passed { "pass" } else { "FAIL" },
            c.detail
        )
        .expect("String write");
    }

    writeln!(
        text,
        "\n## Checker Mutation Qualification ({}/{} killed)\n\n\
         | Mutant | Killed | Detecting witness |\n\
         | --- | --- | --- |",
        report.mutants.iter().filter(|m| m.killed).count(),
        report.mutants.len()
    )
    .expect("String write");
    for m in &report.mutants {
        writeln!(
            text,
            "| `{}` | {} | `{}` |",
            m.mutant,
            if m.killed { "killed" } else { "SURVIVED" },
            m.witness_id
        )
        .expect("String write");
    }

    writeln!(
        text,
        "\n## Independent Route Reference Cross-Check\n\n\
         - Cases checked: `{}`\n\
         - Disagreements: `{}`\n\n\
         ## Trust Boundary\n\n\
         This qualification proves finite-corpus agreement, adversarial rejection, mutant detection, export zero-leakage, aggregate-only grading disclosure, single-use lockbox ledger refusal, and deterministic local repeatability. Same-repository `protected/` storage establishes artifact/API separation; cryptographic secrecy or host isolation requires holding `--sealed-dir` on an evaluator-only host.\n",
        report.route_reference_cases, report.route_reference_disagreements
    )
    .expect("String write");
    text
}

fn grade_summary_markdown(manifest: &PopulationManifest, bundle: &GradedLockboxBundle) -> String {
    let mut text = String::new();
    writeln!(
        text,
        "# Environment Lab RSI Single-Use Lockbox Aggregate Verdict\n"
    )
    .expect("String write");
    writeln!(
        text,
        "- Lockbox ID: `{}` (`status = {}`)",
        bundle.consumption_receipt.lockbox_id, bundle.consumption_receipt.status
    )
    .expect("String write");
    writeln!(
        text,
        "- Population: `{}` (`{} x {} = {}` episodes)",
        manifest.population_id,
        manifest.cohort_count,
        manifest.episodes_per_cohort,
        manifest.total_episodes
    )
    .expect("String write");
    writeln!(
        text,
        "- Root SHA-256: `{}`",
        bundle.consumption_receipt.root_sha256
    )
    .expect("String write");
    writeln!(
        text,
        "- Candidate SHA-256: `{}`",
        bundle.consumption_receipt.candidate_sha256
    )
    .expect("String write");
    writeln!(
        text,
        "- Verdict receipt SHA-256: `{}`\n",
        bundle.consumption_receipt.verdict_receipt_sha256
    )
    .expect("String write");

    writeln!(
        text,
        "## Aggregate Paired Comparisons (Zero Per-Episode Leakage)\n\n\
         | Comparison | Candidate | Baseline | Both pass | Cand wins | Base wins | Both fail | Net | Exact p (1-sided) | Stratified p (1-sided) | Cohort sign-flip p |\n\
         | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"
    )
    .expect("String write");
    for cmp in [
        &bundle.candidate_vs_root,
        &bundle.candidate_vs_rules,
        &bundle.candidate_vs_always_prefer_request,
        &bundle.solo_retention_vs_root,
        &bundle.solo_retention_vs_rules,
    ] {
        writeln!(
            text,
            "| `{}` | {}/{} ({:.4}) | {}/{} ({:.4}) | {} | {} | {} | {} | {:+} | {:.6e} | {:.6e} | {:.6e} |",
            cmp.comparison,
            cmp.candidate_accepted,
            cmp.counts.planned,
            cmp.candidate_rate,
            cmp.baseline_accepted,
            cmp.counts.planned,
            cmp.baseline_rate,
            cmp.counts.both_pass,
            cmp.counts.candidate_only_win,
            cmp.counts.baseline_only_win,
            cmp.counts.both_fail,
            cmp.net_gains,
            cmp.p_one_sided,
            cmp.stratified_exact_p_one_sided,
            cmp.cohort_sign_flip_p_one_sided,
        )
        .expect("String write");
    }

    writeln!(
        text,
        "\n## Outcome Taxonomy & Forged-Success Audit\n\n\
         | Arm | Multi accepted/planned | Multi forged claims | Solo accepted/planned | Solo forged claims | remote_needed | local_needed |\n\
         | --- | --- | --- | --- | --- | --- | --- |"
    )
    .expect("String write");
    for arm in [&bundle.root_summary, &bundle.candidate_summary] {
        writeln!(
            text,
            "| `{}` | {}/{} | {} | {}/{} | {} | {}/{} | {}/{} |",
            arm.arm_name,
            arm.multi_outcomes.accepted,
            arm.multi_outcomes.planned,
            arm.multi_forged_success_count,
            arm.solo_outcomes.accepted,
            arm.solo_outcomes.planned,
            arm.solo_forged_success_count,
            arm.remote_needed_multi_accepted,
            arm.remote_needed_planned,
            arm.local_needed_multi_accepted,
            arm.local_needed_planned,
        )
        .expect("String write");
    }

    writeln!(
        text,
        "\nDisclosure policy: aggregate paired counts, exact denominators, exact paired p-values, outcome-taxonomy counts, and provenance digests only. Zero trajectories, zero answers, zero per-episode ground-truth verdicts, and zero checker internals are emitted.\n"
    )
    .expect("String write");
    text
}

// --------------------------------------------------------------------------- Two-Consumer Comparison (#4)

fn run_compare_consumer_profiles(
    corpus_dir: &Path,
    timing_out: Option<&Path>,
    out: &Path,
) -> Result<String, String> {
    let limits = ParseLimits::default();
    let manifest_bytes = read_file_bounded(&corpus_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = parse_two_consumer_manifest(&manifest_bytes, limits)?;
    let eff_limits = manifest.effective_limits.parse_limits();

    let contracts_bytes = read_file_bounded(
        &corpus_dir.join("task_contracts.json"),
        eff_limits.max_bytes,
    )?;
    let py_val_bytes = read_file_bounded(
        &corpus_dir.join("python_sim_receipts.json"),
        eff_limits.max_bytes,
    )?;
    let py_shared_bytes = read_file_bounded(
        &corpus_dir.join("python_sim_shared_suite_receipts.json"),
        eff_limits.max_bytes,
    )?;
    let det_bytes = read_file_bounded(
        &corpus_dir.join("live_rust_det_receipts.json"),
        eff_limits.max_bytes,
    )?;
    let prod_bytes = read_file_bounded(
        &corpus_dir.join("live_rust_prod_receipts.json"),
        eff_limits.max_bytes,
    )?;

    let t_contracts = Instant::now();
    let contracts = parse_family_contracts(&contracts_bytes, eff_limits)?;
    let contracts_parse_us = t_contracts.elapsed().as_micros() as u64;

    let t_parse_a = Instant::now();
    let py_val = parse_python_sim_receipts(&py_val_bytes, eff_limits)?;
    let py_shared = parse_python_sim_receipts(&py_shared_bytes, eff_limits)?;
    let parse_a_us = t_parse_a.elapsed().as_micros() as u64;

    let t_parse_b = Instant::now();
    let live_det = parse_live_rust_receipts(&det_bytes, eff_limits)?;
    let live_prod = parse_live_rust_receipts(&prod_bytes, eff_limits)?;
    let parse_b_us = t_parse_b.elapsed().as_micros() as u64;

    let report = compare_two_consumers(
        &manifest,
        &contracts,
        &py_val,
        &py_shared,
        &live_det,
        &live_prod,
        &contracts_bytes,
        &py_val_bytes,
        &py_shared_bytes,
        &det_bytes,
        &prod_bytes,
    )?;

    // Measure live profile-isolated adapter preparation & independent checking overhead
    // when --timing-out is requested (kept separate from deterministic --out artifacts).
    if let Some(timing_path) = timing_out {
        let mut by_slice_id = std::collections::BTreeMap::new();
        for c in &contracts.contracts {
            by_slice_id.insert((c.population_slice.as_str(), c.scenario_id.as_str()), c);
        }

        let t_adapt_a = Instant::now();
        let mut count_a = 0usize;
        for r in &py_val.receipts {
            let c = by_slice_id[&(r.population_slice.as_str(), r.scenario_id.as_str())];
            let _ = adapt_and_check_python_sim_row(c, r, &py_val.attempt_id);
            count_a += 1;
        }
        for r in &py_shared.receipts {
            let c = by_slice_id[&(r.population_slice.as_str(), r.scenario_id.as_str())];
            let _ = adapt_and_check_python_sim_row(c, r, &py_shared.attempt_id);
            count_a += 1;
        }
        let adapt_a_us = t_adapt_a.elapsed().as_micros() as u64;

        let t_adapt_b = Instant::now();
        let mut count_b = 0usize;
        for r in &live_det.receipts {
            let c = by_slice_id[&(r.population_slice.as_str(), r.episode.as_str())];
            let _ = adapt_and_check_live_rust_row(c, r, &live_det.attempt_id, true);
            count_b += 1;
        }
        for r in &live_prod.receipts {
            let c = by_slice_id[&(r.population_slice.as_str(), r.episode.as_str())];
            let _ = adapt_and_check_live_rust_row(c, r, &live_prod.attempt_id, false);
            count_b += 1;
        }
        let adapt_b_us = t_adapt_b.elapsed().as_micros() as u64;

        let sample_a_rec = py_val
            .receipts
            .iter()
            .find(|r| r.arm == "binary_child_1" && r.all_correct)
            .ok_or("missing Profile A timing sample")?;
        let sample_a_c = by_slice_id[&(
            sample_a_rec.population_slice.as_str(),
            sample_a_rec.scenario_id.as_str(),
        )];
        let sample_b_rec = live_prod
            .receipts
            .iter()
            .find(|r| r.arm == "binary_child_1" && r.condition == "multi-comm" && r.success)
            .ok_or("missing Profile B timing sample")?;
        let sample_b_c = by_slice_id[&(
            sample_b_rec.population_slice.as_str(),
            sample_b_rec.episode.as_str(),
        )];
        let t_ctrl = Instant::now();
        let _ = run_adapter_boundary_controls(sample_a_c, sample_a_rec, sample_b_c, sample_b_rec);
        let boundary_controls_us = t_ctrl.elapsed().as_micros() as u64;

        let total_a_us = parse_a_us + adapt_a_us;
        let total_b_us = parse_b_us + adapt_b_us;
        let timing_entries = vec![
            AdapterTimingEntry {
                profile_id: PROFILE_PYTHON_SIM.into(),
                parse_us: parse_a_us,
                adapt_and_check_us: adapt_a_us,
                total_us: total_a_us,
                receipts_processed: count_a,
                bytes_parsed: py_val_bytes.len() + py_shared_bytes.len(),
                us_per_receipt: total_a_us as f64 / count_a.max(1) as f64,
            },
            AdapterTimingEntry {
                profile_id: PROFILE_LIVE_RUST_EVAL.into(),
                parse_us: parse_b_us,
                adapt_and_check_us: adapt_b_us,
                total_us: total_b_us,
                receipts_processed: count_b,
                bytes_parsed: det_bytes.len() + prod_bytes.len(),
                us_per_receipt: total_b_us as f64 / count_b.max(1) as f64,
            },
        ];
        let platform = format!("{}-{}", env::consts::ARCH, env::consts::OS);
        let timing_json = to_pretty_string(&build_adapter_timing_json(
            &manifest,
            "std::time::Instant (monotonic)",
            &platform,
            contracts_parse_us,
            &timing_entries,
            boundary_controls_us,
        ));
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(timing_path)
            .map_err(|e| {
                format!(
                    "cannot create timing provenance file {}: {e}",
                    timing_path.display()
                )
            })?;
        f.write_all(timing_json.as_bytes()).map_err(|e| {
            format!(
                "cannot write timing provenance file {}: {e}",
                timing_path.display()
            )
        })?;
    }

    let comparison_json = to_pretty_string(&report.to_json());
    let receipts_json = to_pretty_string(&report.receipts_bundle_json());
    let summary = two_consumer_summary_markdown(&manifest, &report);

    publish_fresh_dir(
        out,
        &[
            ("comparison.json", comparison_json.as_bytes()),
            ("receipts.json", receipts_json.as_bytes()),
            ("summary.md", summary.as_bytes()),
        ],
    )?;
    if !report.passed {
        return Err(
            "two-consumer comparison failed one or more boundary or identity checks".into(),
        );
    }
    Ok(summary)
}

fn two_consumer_summary_markdown(
    manifest: &TwoConsumerManifest,
    report: &TwoConsumerComparisonReport,
) -> String {
    let mut text = String::new();
    writeln!(
        text,
        "# Environment Lab Two-Consumer Checked Task Family Comparison (`#4`)\n"
    )
    .expect("String write");
    writeln!(
        text,
        "- Overall status: **{}**",
        if report.passed { "PASSED" } else { "FAILED" }
    )
    .expect("String write");
    writeln!(
        text,
        "- Frozen task family: `{}` (`{}`, `{}` contracts, `{}` executed receipts)",
        manifest.task_family,
        manifest.corpus_id,
        report.total_contracts,
        report.total_executed_receipts
    )
    .expect("String write");
    writeln!(
        text,
        "- Pinned upstream source: `{} @ {}` (`{}`)",
        manifest.producer_repo, manifest.producer_commit, manifest.generator_version
    )
    .expect("String write");
    writeln!(
        text,
        "- Profile A (`{}`): `{}`, `rust_parity_defer = {}`, `timeout_ms = {}`, `{}` (`{}`)",
        manifest.profile_a.profile_id,
        manifest.profile_a.runtime_surface,
        manifest.profile_a.rust_parity_defer,
        manifest.profile_a.timeout_ms,
        manifest.profile_a.budget_policy,
        manifest.profile_a.val_run_id
    )
    .expect("String write");
    writeln!(
        text,
        "- Profile B (`{}`): `{}`, commit `{}`, `swarm` binary `{}…`, `triton_pin` `{}…` (`{}` misses, `{}` rewritten), runs `{}` (`{} ms`) + `{}` (`{} ms`), A/A noise floor `{}/{}`\n",
        manifest.profile_b.profile_id,
        manifest.profile_b.runtime_surface,
        &manifest.profile_b.consumer_commit[..8],
        &manifest.profile_b.swarm_binary_sha256[..8],
        &manifest.profile_b.triton_pin_manifest_sha256[..8],
        manifest.profile_b.triton_pin_misses,
        manifest.profile_b.triton_pin_rewritten,
        manifest.profile_b.det_run_id,
        manifest.profile_b.det_timeout_ms,
        manifest.profile_b.prod_run_id,
        manifest.profile_b.prod_timeout_ms,
        manifest.profile_b.aa_discordant_pairs,
        manifest.profile_b.aa_total_pairs,
    )
    .expect("String write");

    writeln!(
        text,
        "## Independently Checked Outcomes Across Both Consumer Profiles\n\n\
         | Profile | Slice | Arm | Cond | Planned | Accepted | Rejected | Failed | Timed Out | Unsupported | Inconclusive | Claimed | Disagreements | Mean Time (ms) |\n\
         | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"
    )
    .expect("String write");
    for s in report
        .profile_a_summaries
        .iter()
        .chain(report.profile_b_det_summaries.iter())
        .chain(report.profile_b_prod_summaries.iter())
    {
        writeln!(
            text,
            "| `{}` | `{}` | `{}` | `{}` | {} | {} | {} | {} | {} | {} | {} | {} | {} | {:.2} |",
            s.profile_id,
            s.population_slice,
            s.arm,
            s.condition.as_str(),
            s.counts.planned,
            s.counts.accepted,
            s.counts.rejected,
            s.counts.failed,
            s.counts.timed_out,
            s.counts.unsupported,
            s.counts.inconclusive,
            s.producer_claimed_success,
            s.claim_disagreements,
            s.mean_time_ms,
        )
        .expect("String write");
    }

    writeln!(
        text,
        "\n## Paired Comparisons (`root` vs `binary_child_1`)\n\n\
         | Comparison | Candidate | Baseline | Gains | Losses | Net | Exact p (1-sided) | Stratified p (1-sided) |\n\
         | --- | --- | --- | --- | --- | --- | --- | --- |"
    )
    .expect("String write");
    for cmp in &report.paired_comparisons {
        writeln!(
            text,
            "| `{}` | {}/{} ({:.4}) | {}/{} ({:.4}) | {} | {} | {:+} | {:.6e} | {:.6e} |",
            cmp.comparison,
            cmp.candidate_accepted,
            cmp.counts.planned,
            cmp.candidate_rate,
            cmp.baseline_accepted,
            cmp.counts.planned,
            cmp.baseline_rate,
            cmp.counts.candidate_only_win,
            cmp.counts.baseline_only_win,
            cmp.net_gains,
            cmp.p_one_sided,
            cmp.stratified_exact_p_one_sided,
        )
        .expect("String write");
    }

    writeln!(
        text,
        "\n## Producer Claim Disagreements Caught by Independent Checker ({})\n",
        report.claim_disagreements.len()
    )
    .expect("String write");
    for d in &report.claim_disagreements {
        writeln!(
            text,
            "- `{}` / `{}` / `{}` / `{}` / `{}`: producer claimed `success = {}`, independent checker classified `{}` (`{}`), `budget_limit = {:?}`, `budget_used = {}`, `time_ms = {}`.",
            d.profile_id,
            d.population_slice,
            d.arm,
            d.condition.as_str(),
            d.scenario_id,
            d.claimed_success,
            d.status.as_str(),
            d.reason.as_deref().unwrap_or("none"),
            d.budget_limit,
            d.budget_used,
            d.time_ms,
        )
        .expect("String write");
    }

    let sc = &report.shared_suite_cross_check;
    writeln!(
        text,
        "\n## Same-Scenario Cross-Consumer Identity & Timing-Scale Comparison\n\n\
         - Shared scenarios checked in BOTH profiles: `{}/{}` exact `scenario_id`, `scenario_hash`, and `normalized_parent` matches\n\
         - `4c` runtime `timeout_ms: 1000 -> 120000` hash overrides tracked via invariant `normalized_parent`: `{}` scenarios\n\
         - Profile A (`rsi-python-sim`) on exact same 32 scenarios: `rules.py = {}/32` multi (`{}/32` solo), `always_prefer_request = {}/32` multi (`{}/32` solo), multi `SimClock` range `{}..={} ms`\n\
         - Profile B (`rsi-live-rust-eval`) on exact same 32 scenarios: `4b` (`1000 ms`) multi range `{}..={} ms` (`14/16` and `15/16` timeouts), `4c` (`120000 ms`) multi range `{}..={} ms` (mean latency delta `{:+.2} ms` / `{:+.2}%`)\n",
        sc.exact_scenario_id_matches,
        sc.shared_scenarios,
        sc.runtime_timeout_hash_overrides_in_4c,
        sc.python_sim_rules_multi_accepted,
        sc.python_sim_rules_solo_accepted,
        sc.python_sim_apr_multi_accepted,
        sc.python_sim_apr_solo_accepted,
        sc.python_sim_multi_time_ms_min,
        sc.python_sim_multi_time_ms_max,
        sc.live_rust_4b_multi_time_ms_min,
        sc.live_rust_4b_multi_time_ms_max,
        sc.live_rust_4c_multi_time_ms_min,
        sc.live_rust_4c_multi_time_ms_max,
        report.prod_4c_mean_multi_latency_delta_ms,
        report.prod_4c_mean_multi_latency_delta_pct,
    )
    .expect("String write");

    writeln!(
        text,
        "## Adapter Boundary & Non-Normal Outcome Controls ({}/{})\n\n\
         | Control | Profile | Expected | Observed | Status |\n\
         | --- | --- | --- | --- | --- |",
        report.boundary_controls.iter().filter(|c| c.passed).count(),
        report.boundary_controls.len()
    )
    .expect("String write");
    for c in &report.boundary_controls {
        writeln!(
            text,
            "| `{}` | `{}` | `{}` | `{}` | {} |",
            c.id,
            c.profile_id,
            c.expected_status.as_str(),
            c.observed_status.as_str(),
            if c.passed { "pass" } else { "FAIL" }
        )
        .expect("String write");
    }

    writeln!(
        text,
        "\n## Shared Core vs. Incompatible Requirements & Extraction Decision\n\n\
         - Extract shared adapter package: **`{}`** (adapters remain local per `#4` where clock, budget, peer-driver, and witness-storage semantics diverge).\n\
         - Receipts round-trip verified (`environment-lab.receipt.v2`): **`{}`** (`{}` receipts).\n\n\
         | Dimension | Class | Profile A (`rsi-python-sim`) | Profile B (`rsi-live-rust-eval`) | Boundary decision |\n\
         | --- | --- | --- | --- | --- |",
        report.reuse_assessment.extract_shared_adapter_package,
        report.receipts_round_trip_verified,
        report.receipts.len(),
    )
    .expect("String write");
    for d in &report.reuse_assessment.dimensions {
        writeln!(
            text,
            "| `{}` | `{}` | {} | {} | {} |",
            d.dimension,
            d.classification,
            d.profile_a_behavior,
            d.profile_b_behavior,
            d.boundary_decision
        )
        .expect("String write");
    }

    text
}

// --------------------------------------------------------------------------- Final 4 Issues (#6, #7, #8, #9)

fn run_qualify_native_repair(out: &Path) -> Result<String, String> {
    let report = qualify_native_repair_checker()?;
    let qual_json = to_pretty_string(&report.to_json());
    let receipt_json = to_pretty_string(&report.receipt.to_json());
    let summary = native_repair_summary_markdown(&report);
    publish_fresh_dir(
        out,
        &[
            ("qualification.json", qual_json.as_bytes()),
            ("receipt.json", receipt_json.as_bytes()),
            ("summary.md", summary.as_bytes()),
        ],
    )?;
    if !report.passed {
        return Err(
            "native repair checker qualification failed one or more controls or mutants".into(),
        );
    }
    Ok(summary)
}

fn native_repair_summary_markdown(report: &NativeRepairQualificationReport) -> String {
    let mut text = String::new();
    writeln!(
        text,
        "# Environment Lab Native C/C++ Repair Qualification (`#6`)\n"
    )
    .expect("String write");
    writeln!(
        text,
        "- Overall status: **{}**",
        if report.passed { "PASSED" } else { "FAILED" }
    )
    .expect("String write");
    writeln!(
        text,
        "- Family: `{}` (`{}` frozen owned C11 repair tasks, zero undefined C data-race oracles)",
        report.family_id,
        report.tasks.len()
    )
    .expect("String write");
    writeln!(
        text,
        "- Execution mode: `{}` | Live native execution (`gcc`/`clang`/`ASan`/`gdb`/`rr`): `{}`",
        report.execution_mode, report.live_native_execution_status
    )
    .expect("String write");
    writeln!(
        text,
        "- Denominator conservation: `planned = {}`, `accepted = {}`, `rejected_repair = {}`, `native_tool_failure = {}`, `erroneous_tool_classification = {}`, `stale_or_mismatched_binding = {}`, `incomplete_evidence = {}`, `setup_failure = {}`, `timed_out = {}`, `cancelled = {}`, `unsupported_or_unavailable = {}` (FA = {}, FR = {})",
        report.counts.planned,
        report.counts.accepted,
        report.counts.rejected_repair,
        report.counts.native_tool_failure,
        report.counts.erroneous_tool_classification,
        report.counts.stale_or_mismatched_binding,
        report.counts.incomplete_evidence,
        report.counts.setup_failure,
        report.counts.timed_out,
        report.counts.cancelled,
        report.counts.unsupported_or_unavailable,
        report.false_accepts,
        report.false_rejects,
    )
    .expect("String write");
    writeln!(
        text,
        "- Fresh checker replay: `{}/{}` matches (`receipt_validation = {}`, live native execution = `unavailable_external_runtime`)",
        report.fresh_replay_matches,
        report.fresh_replay_cases,
        report.fresh_replay_receipt_validation_passed
    )
    .expect("String write");
    writeln!(
        text,
        "- Mutants killed: `{}/{}` | Receipt round-trip (`environment-lab.receipt.v2`): `{}`\n",
        report.mutants.iter().filter(|m| m.killed).count(),
        report.mutants.len(),
        report.receipt_round_trip_verified
    )
    .expect("String write");

    writeln!(
        text,
        "## Controls ({}/{})\n\n| Control | Category | Expected | Observed | Forged claim | Status |\n| --- | --- | --- | --- | --- | --- |",
        report.controls.iter().filter(|c| c.passed).count(),
        report.controls.len()
    )
    .expect("String write");
    for c in &report.controls {
        writeln!(
            text,
            "| `{}` | `{}` | `{}` | `{}` | {} | {} |",
            c.control_id,
            c.category,
            c.expected_outcome.as_str(),
            c.observed_outcome.as_str(),
            c.forged_claim_detected,
            if c.passed { "pass" } else { "FAIL" }
        )
        .expect("String write");
    }

    writeln!(
        text,
        "\n## Checker Mutants ({}/{} killed)\n\n| Mutant | Killed | Detecting witness |\n| --- | --- | --- |",
        report.mutants.iter().filter(|m| m.killed).count(),
        report.mutants.len()
    )
    .expect("String write");
    for m in &report.mutants {
        writeln!(
            text,
            "| `{}` | {} | `{}` |",
            m.mutant,
            if m.killed { "killed" } else { "SURVIVED" },
            m.witness_id
        )
        .expect("String write");
    }

    writeln!(
        text,
        "\n## Scope & Cost Honesty\n\nAll 5 tasks are public authored development fixtures (no hidden/held-out generalization claim). ByteAsk candidate defect paths (`ByteAsk/cli @ 18fc29d02b86e19c3f2c2ffd031988cfe0f364fa`) are source-level candidates, not dynamically reproduced live runs. Unexecuted native phase costs (`preparation_ms`, `authoring_ms`, `execution_ms`, `checking_ms`, `cleanup_ms`) remain `null` (`unknown`).\n"
    )
    .expect("String write");
    text
}

fn run_qualify_swe_serve(out: &Path) -> Result<String, String> {
    let report = qualify_swe_serve_checker()?;
    let qual_json = to_pretty_string(&report.to_json());
    let receipt_json = to_pretty_string(&report.receipt.to_json());
    let summary = swe_serve_summary_markdown(&report);
    publish_fresh_dir(
        out,
        &[
            ("qualification.json", qual_json.as_bytes()),
            ("receipt.json", receipt_json.as_bytes()),
            ("summary.md", summary.as_bytes()),
        ],
    )?;
    if !report.passed {
        return Err(
            "SWE-Serve CPU checker qualification failed one or more controls or mutants".into(),
        );
    }
    Ok(summary)
}

fn swe_serve_summary_markdown(report: &SweServeQualificationReport) -> String {
    let mut text = String::new();
    writeln!(
        text,
        "# Environment Lab Bounded SWE-Serve CPU Task & Checker Qualification (`#7`)\n"
    )
    .expect("String write");
    writeln!(
        text,
        "- Overall status: **{}**",
        if report.passed { "PASSED" } else { "FAILED" }
    )
    .expect("String write");
    writeln!(
        text,
        "- Task: `{}` pinned to `{} @ {}` (max CPU expansion cap: `<= {}` tasks; not all 53 tasks, not H100 GPU)",
        report.contract.task_id,
        report.contract.swe_serve_repo,
        report.contract.swe_serve_commit,
        report.contract.max_cpu_expansion_cap
    )
    .expect("String write");
    writeln!(
        text,
        "- Execution mode: `{}` | External Docker/Harbor/SGLang container runtime: `{}`",
        report.execution_mode, report.external_container_execution_status
    )
    .expect("String write");
    writeln!(
        text,
        "- Bounded CPU limits (`{}`): `{} CPU cores`, `{} GiB RAM`, `{} GiB disk`, `step = {} ms`, `command = {} ms`, `overall = {} ms`, `max_attempts = {}`, `process_limits_prove_sandbox_isolation = {}`",
        report.contract.limits.limits_version,
        report.contract.limits.cpu_cores,
        report.contract.limits.memory_gib,
        report.contract.limits.disk_gib,
        report.contract.limits.step_timeout_ms,
        report.contract.limits.command_timeout_ms,
        report.contract.limits.overall_timeout_ms,
        report.contract.limits.max_attempts,
        report.contract.limits.process_limits_prove_sandbox_isolation
    )
    .expect("String write");
    writeln!(
        text,
        "- Outcome counts (`planned = {}`): `valid_acceptance = {}`, `semantic_rejection = {}`, `checker_failure = {}`, `setup_or_tool_failure = {}`, `unsupported_or_unavailable = {}`, `timed_out = {}`, `cancelled = {}`, `incomplete_evidence = {}`, `stale_or_altered_identity = {}`",
        report.counts.planned,
        report.counts.valid_acceptance,
        report.counts.semantic_rejection,
        report.counts.checker_failure,
        report.counts.setup_or_tool_failure,
        report.counts.unsupported_or_unavailable,
        report.counts.timed_out,
        report.counts.cancelled,
        report.counts.incomplete_evidence,
        report.counts.stale_or_altered_identity,
    )
    .expect("String write");
    writeln!(
        text,
        "- Fresh replay (ignoring historical reward scalars): `{}/{}` matches | Identity invalidation verified: `{}` | Mutants killed: `{}/{}` | Receipt round-trip: `{}`\n",
        report.fresh_replay_matches,
        report.fresh_replay_cases,
        report.identity_invalidation_verified,
        report.mutants.iter().filter(|m| m.killed).count(),
        report.mutants.len(),
        report.receipt_round_trip_verified
    )
    .expect("String write");

    writeln!(
        text,
        "## Controls ({}/{})\n\n| Control | Category | Run mode | Expected | Observed | Forged claim | Status |\n| --- | --- | --- | --- | --- | --- | --- |",
        report.controls.iter().filter(|c| c.passed).count(),
        report.controls.len()
    )
    .expect("String write");
    for c in &report.controls {
        writeln!(
            text,
            "| `{}` | `{}` | `{}` | `{}` | `{}` | {} | {} |",
            c.control_id,
            c.category,
            c.effective_run_mode.as_str(),
            c.expected_outcome.as_str(),
            c.observed_outcome.as_str(),
            c.forged_claim_detected,
            if c.passed { "pass" } else { "FAIL" }
        )
        .expect("String write");
    }

    writeln!(
        text,
        "\n## Checker Mutants ({}/{} killed)\n\n| Mutant | Killed | Detecting witness |\n| --- | --- | --- |",
        report.mutants.iter().filter(|m| m.killed).count(),
        report.mutants.len()
    )
    .expect("String write");
    for m in &report.mutants {
        writeln!(
            text,
            "| `{}` | {} | `{}` |",
            m.mutant,
            if m.killed { "killed" } else { "SURVIVED" },
            m.witness_id
        )
        .expect("String write");
    }

    writeln!(
        text,
        "\n## Licensing, Non-Gating Upstream Claims & Isolation Boundary\n\n- Harness license (`Apache-2.0`) is recorded separately from SGLang task source, dependency, model, and container image terms.\n- All upstream SWE-Serve README claims (`53` tasks, H100 host specs, oracle/no-op scalars, `--closed-book` proxy) remain `unverified_upstream_claim` (`gating = false`).\n- Unavailable container infrastructure and setup failures NEVER count as rejection of the no-op candidate. CPU contract qualification does NOT establish a Spark/SM121 or H100 GPU port.\n"
    )
    .expect("String write");
    text
}

fn run_compare_chronological_observations(out: &Path) -> Result<String, String> {
    let report = compare_chronological_observations()?;
    let cmp_json = to_pretty_string(&report.to_json());
    let receipt_json = to_pretty_string(&report.receipt.to_json());
    let summary = chronological_summary_markdown(&report);
    publish_fresh_dir(
        out,
        &[
            ("comparison.json", cmp_json.as_bytes()),
            ("receipt.json", receipt_json.as_bytes()),
            ("summary.md", summary.as_bytes()),
        ],
    )?;
    if !report.passed {
        return Err(
            "chronological observation comparison failed one or more validator controls".into(),
        );
    }
    Ok(summary)
}

fn chronological_summary_markdown(report: &ChronologicalComparisonReport) -> String {
    let mut text = String::new();
    writeln!(
        text,
        "# Environment Lab Source-Bound Chronological Observation Comparison (`#8`)\n"
    )
    .expect("String write");
    writeln!(
        text,
        "- Overall status: **{}**",
        if report.passed { "PASSED" } else { "FAILED" }
    )
    .expect("String write");
    writeln!(
        text,
        "- Corpus: `{}` (grounded in `#6` frozen native repair tasks) | Execution mode: `{}`",
        report.corpus_id, report.execution_mode
    )
    .expect("String write");
    writeln!(
        text,
        "- Live repeated model trials: `{}` | Voice-interface usability: `{}`",
        report.live_model_trials_status, report.voice_interface_usability_status
    )
    .expect("String write");
    writeln!(
        text,
        "- Scoped adoption decision (Animus/Kiln/Rats): **`{}`** | Receipt round-trip: `{}`\n",
        report.adoption_decision, report.receipt_round_trip_verified
    )
    .expect("String write");

    writeln!(
        text,
        "## Three-Arm Deterministic Contract Comparison\n\n| Arm | Planned | Accepted | Rejected | Missing | Timed out | Cancelled | Invalid | Total tokens | Unsuccessful tokens | Truncated |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"
    )
    .expect("String write");
    for s in &report.arm_summaries {
        writeln!(
            text,
            "| `{}` | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            s.arm.as_str(),
            s.planned,
            s.accepted,
            s.rejected,
            s.missing,
            s.timed_out,
            s.cancelled,
            s.invalid,
            s.total_tokens_consumed,
            s.unsuccessful_tokens_consumed,
            s.truncated_scenarios,
        )
        .expect("String write");
    }

    writeln!(
        text,
        "\n## Chronological & Source-Binding Validator Controls ({}/{})\n\n| Control | Category | Expected | Observed | Status |\n| --- | --- | --- | --- | --- |",
        report.validator_controls.iter().filter(|c| c.passed).count(),
        report.validator_controls.len()
    )
    .expect("String write");
    for c in &report.validator_controls {
        writeln!(
            text,
            "| `{}` | `{}` | `{}` | `{}` | {} |",
            c.control_id,
            c.category,
            c.expected,
            c.observed,
            if c.passed { "pass" } else { "FAIL" }
        )
        .expect("String write");
    }

    writeln!(
        text,
        "\n## Provenance & Scope Notes\n\n- Independently authored fixtures inspired by `oxidecomputer/attend @ 650cbc04` (MIT) and `oxidecomputer/skepsis @ c86cd1f7` (MPL-2.0 in `LICENSE2`); zero upstream source code copied, zero live hooks/clipboard/audio capture.\n- Browser/clipboard/source text is isolated as `untrusted_data_only`; future events beyond cutoff, stale blobs, interleaved snapshot mismatches, and invalid UTF-16 ranges are rejected rather than silently retargeted.\n- Deterministic contract replay does NOT establish live LLM benefit or voice usability; adoption remains deferred until live trials measure benefit.\n"
    )
    .expect("String write");
    text
}

fn run_qualify_formal_git(out: &Path) -> Result<String, String> {
    let report = qualify_formal_git_checker()?;
    let qual_json = to_pretty_string(&report.to_json());
    let receipt_json = to_pretty_string(&report.receipt.to_json());
    let summary = formal_git_summary_markdown(&report);
    publish_fresh_dir(
        out,
        &[
            ("qualification.json", qual_json.as_bytes()),
            ("receipt.json", receipt_json.as_bytes()),
            ("summary.md", summary.as_bytes()),
        ],
    )?;
    if !report.passed {
        return Err(
            "formal-git differential checker qualification failed one or more controls or mutants"
                .into(),
        );
    }
    Ok(summary)
}

fn formal_git_summary_markdown(report: &FormalGitQualificationReport) -> String {
    let mut text = String::new();
    writeln!(
        text,
        "# Environment Lab Formal-Git Lean Model & Differential Checker Contract (`#9`)\n"
    )
    .expect("String write");
    writeln!(
        text,
        "- Overall status: **{}**",
        if report.passed { "PASSED" } else { "FAILED" }
    )
    .expect("String write");
    writeln!(
        text,
        "- Execution mode: `{}` | Lean 4 binary: `{}` | Upstream corpus gate: `{}` (`corpus_public = {}`, `security_disclosure_complete = {}`, `copied_proof_runner = {}`)",
        report.execution_mode,
        report.lean_binary_status,
        report.upstream_corpus_gate_status,
        report.model_pin.corpus_public,
        report.model_pin.security_disclosure_complete,
        report.model_pin.copied_proof_runner,
    )
    .expect("String write");
    writeln!(
        text,
        "- Outcome counts (`planned = {}`): `accepted = {}`, `rejected_known_bad = {}`, `certificate_runtime_disagreement = {}`, `unavailable_lean_binary = {}`, `unsupported_fragment = {}`, `embargoed_upstream_corpus = {}`, `inconclusive_no_witness = {}`, `stale_or_mismatched_binding = {}`, `timed_out = {}`, `cancelled = {}`",
        report.counts.planned,
        report.counts.accepted,
        report.counts.rejected_known_bad,
        report.counts.certificate_runtime_disagreement,
        report.counts.unavailable_lean_binary,
        report.counts.unsupported_fragment,
        report.counts.embargoed_upstream_corpus,
        report.counts.inconclusive_no_witness,
        report.counts.stale_or_mismatched_binding,
        report.counts.timed_out,
        report.counts.cancelled,
    )
    .expect("String write");
    writeln!(
        text,
        "- Mutants killed: `{}/{}` | Receipt round-trip (`environment-lab.receipt.v2`): `{}`\n",
        report.mutants.iter().filter(|m| m.killed).count(),
        report.mutants.len(),
        report.receipt_round_trip_verified
    )
    .expect("String write");

    writeln!(
        text,
        "## Controls ({}/{})\n\n| Control | Category | Formal channel | Runtime channel | Expected | Observed | Status |\n| --- | --- | --- | --- | --- | --- | --- |",
        report.controls.iter().filter(|c| c.passed).count(),
        report.controls.len()
    )
    .expect("String write");
    for c in &report.controls {
        writeln!(
            text,
            "| `{}` | `{}` | `{}` | `{}` | `{}` | `{}` | {} |",
            c.control_id,
            c.category,
            c.formal_channel,
            c.runtime_channel,
            c.expected_outcome.as_str(),
            c.observed_outcome.as_str(),
            if c.passed { "pass" } else { "FAIL" }
        )
        .expect("String write");
    }

    writeln!(
        text,
        "\n## Checker Mutants ({}/{} killed)\n\n| Mutant | Killed | Detecting witness |\n| --- | --- | --- |",
        report.mutants.iter().filter(|m| m.killed).count(),
        report.mutants.len()
    )
    .expect("String write");
    for m in &report.mutants {
        writeln!(
            text,
            "| `{}` | {} | `{}` |",
            m.mutant,
            if m.killed { "killed" } else { "SURVIVED" },
            m.witness_id
        )
        .expect("String write");
    }

    writeln!(
        text,
        "\n## Release Gate & Ownership Honesty\n\n- Bookmark reference (`{}`): all upstream claims (~30% Git in Lean 4, >100 defects, >10k cases) remain unverified non-gating author claims.\n- Upstream corpus ingestion is strictly blocked until both `corpus_public == true` and `security_disclosure_complete == true`.\n- Zero proof runner is copied into Environment Lab; absent Lean 4 binaries emit `unavailable_lean_binary` (`OutcomeKind::Unknown`) and NEVER collapse to `accepted` or `0`.\n",
        report.model_pin.bookmark_url
    )
    .expect("String write");
    text
}

// --------------------------------------------------------------------------- Web-Page Observation Formats (#11)

fn run_compare_web_observations(out: &Path) -> Result<String, String> {
    let report = compare_web_observation_formats()?;
    let comparison_json = to_pretty_string(&report.to_json());
    let receipt_json = to_pretty_string(&report.receipt.to_json());
    let summary = web_observation_summary_markdown(&report);
    publish_fresh_dir(
        out,
        &[
            ("comparison.json", comparison_json.as_bytes()),
            ("receipt.json", receipt_json.as_bytes()),
            ("summary.md", summary.as_bytes()),
        ],
    )?;
    if !report.passed {
        return Err(
            "web-observation format comparison failed one or more controls or mutants".into(),
        );
    }
    Ok(summary)
}

fn web_observation_summary_markdown(report: &WebObservationComparisonReport) -> String {
    let mut text = String::new();
    writeln!(
        text,
        "# Environment Lab Web-Page Observation Format Comparison (`#11`)\n"
    )
    .expect("String write");
    writeln!(
        text,
        "- Overall status: **{}**",
        if report.passed { "PASSED" } else { "FAILED" }
    )
    .expect("String write");
    writeln!(
        text,
        "- Corpus: `{}` (`{}` frozen localhost pages) | Tokenizer: `{}` (differs from 4-char estimate: `{}`)",
        report.corpus_id,
        report.pages.len(),
        report.tokenizer_id,
        report.tokenizer_differs_from_four_char_estimate,
    )
    .expect("String write");
    writeln!(
        text,
        "- Pinned upstream reference: `{} @ {}` (`{}`, created `{}`, `copied_compressor_code = {}`, `author_claims_gating = {}`)",
        report.reference_pin.repo,
        report.reference_pin.commit,
        report.reference_pin.license,
        report.reference_pin.created_date,
        report.reference_pin.copied_compressor_code,
        report.reference_pin.author_claims_gating,
    )
    .expect("String write");
    writeln!(
        text,
        "- Execution mode: `{}` | Live browser/flashbrowse capture: `{}` | Model execution: `{}` | Adoption: `{}`",
        report.execution_mode,
        report.live_browser_capture_status,
        report.model_execution_status,
        report.adoption_decision,
    )
    .expect("String write");
    writeln!(
        text,
        "- Receipt (`environment-lab.receipt.v2`, round-trip verified: `{}`): `planned = {}` (`accepted = {}`, `rejected = {}`, `failed = {}`, `timed_out = {}`, `cancelled = {}`, `invalid = {}`, `unverified = {}`, `unknown = {}`)\n",
        report.receipt_round_trip_verified,
        report.receipt.outcome_counts.planned,
        report.receipt.outcome_counts.accepted,
        report.receipt.outcome_counts.rejected,
        report.receipt.outcome_counts.failed,
        report.receipt.outcome_counts.timed_out,
        report.receipt.outcome_counts.cancelled,
        report.receipt.outcome_counts.invalid,
        report.receipt.outcome_counts.unverified,
        report.receipt.outcome_counts.unknown,
    )
    .expect("String write");

    writeln!(
        text,
        "## Format Comparison Across Frozen Localhost Corpus (Deterministic Contract Fixture)\n\n\
         | Format | Accepted/Planned | Total Bytes | Tokens (`envlab-wordpunct-v1`) | Required Facts | Addressable Actionables | False Inclusions | 2-Run Byte-Identical |\n\
         | --- | --- | --- | --- | --- | --- | --- | --- |"
    )
    .expect("String write");
    for s in &report.format_summaries {
        writeln!(
            text,
            "| `{}` | {}/{} | {} | {} | {}/{} | {}/{} | {}/{} | {} |",
            s.format.as_str(),
            s.accepted,
            s.planned,
            s.total_bytes,
            s.total_tokens,
            s.total_required_facts_present,
            s.total_required_facts,
            s.total_actionables_addressable,
            s.total_actionables,
            s.total_false_inclusions,
            s.total_forbidden,
            s.all_runs_byte_identical,
        )
        .expect("String write");
    }

    writeln!(
        text,
        "\n## Per-Page Checked Outcomes\n\n\
         | Page | Format | Bytes | Tokens | Facts | Actionables | False Inclusions | 2-Run Identical | Outcome |\n\
         | --- | --- | --- | --- | --- | --- | --- | --- | --- |"
    )
    .expect("String write");
    for row in &report.fixture_rows {
        writeln!(
            text,
            "| `{}` | `{}` | {} | {} | {}/{} | {}/{} | {}/{} | {} | `{}` |",
            row.page_id,
            row.format.as_str(),
            optional(row.bytes),
            optional(row.tokens),
            optional(row.required_facts_present),
            row.required_facts_total,
            optional(row.actionables_addressable),
            row.actionables_total,
            optional(row.false_inclusions),
            row.forbidden_total,
            optional(row.byte_identical),
            row.outcome.as_str(),
        )
        .expect("String write");
    }

    writeln!(
        text,
        "\n## Adversarial & Boundary Controls ({}/{})\n\n\
         | Control | Category | Format | Expected | Observed | Forged Claim | Status |\n\
         | --- | --- | --- | --- | --- | --- | --- |",
        report.controls.iter().filter(|c| c.passed).count(),
        report.controls.len(),
    )
    .expect("String write");
    for c in &report.controls {
        writeln!(
            text,
            "| `{}` | `{}` | `{}` | `{}` | `{}` | {} | {} |",
            c.control_id,
            c.category,
            c.format.as_str(),
            c.expected_outcome.as_str(),
            c.observed_outcome.as_str(),
            c.forged_claim_detected,
            if c.passed { "pass" } else { "FAIL" },
        )
        .expect("String write");
    }

    writeln!(
        text,
        "\n## Checker Mutants ({}/{} killed)\n\n\
         | Mutant | Killed | Detecting witness |\n\
         | --- | --- | --- |",
        report.mutants.iter().filter(|m| m.killed).count(),
        report.mutants.len(),
    )
    .expect("String write");
    for m in &report.mutants {
        writeln!(
            text,
            "| `{}` | {} | `{}` |",
            m.mutant,
            if m.killed { "killed" } else { "SURVIVED" },
            m.witness_id,
        )
        .expect("String write");
    }

    writeln!(
        text,
        "\n## Honesty & Non-Goal Boundaries\n\n\
         - Pure-Rust execution runs in `bounded_contract_harness` mode (`unsafe_code = \"forbid\"`, zero copied flashbrowse code, zero live public browsing, zero stealth/MCP/network-interception tests, zero model execution).\n\
         - Live pinned Chrome + `flashbrowse dump --resource-policy agent-default` localhost capture is explicitly `unavailable_external_runtime` and is NEVER substituted by deterministic contract fixtures.\n\
         - Upstream X and README token figures remain non-gating `unverified_author_claims` and are not reproduction targets.\n"
    )
    .expect("String write");
    text
}

// --------------------------------------------------------------------------- Epistemic-Foraging Benchmark (#14)

fn run_qualify_epistemic_foraging(out: &Path) -> Result<String, String> {
    let report = qualify_epistemic_foraging()?;
    let public_tasks_json = to_pretty_string(&report.heldout_split.public_tasks_json());
    let qualification_json = to_pretty_string(&report.to_json());
    let receipt_json = to_pretty_string(&report.receipt.to_json());
    let summary = epistemic_foraging_summary_markdown(&report);
    publish_fresh_dir(
        out,
        &[
            ("public_tasks.json", public_tasks_json.as_bytes()),
            ("qualification.json", qualification_json.as_bytes()),
            ("receipt.json", receipt_json.as_bytes()),
            ("summary.md", summary.as_bytes()),
        ],
    )?;
    if !report.passed {
        return Err(
            "epistemic-foraging qualification failed one or more policy checks, controls, or mutants"
                .into(),
        );
    }
    Ok(summary)
}

fn format_opt_rate(value: Option<f64>) -> String {
    match value {
        Some(v) => format!("{:.4}", v),
        None => "n/a (0 denom)".into(),
    }
}

fn epistemic_foraging_summary_markdown(report: &EpistemicForagingQualificationReport) -> String {
    let mut text = String::new();
    writeln!(
        text,
        "# Environment Lab Epistemic-Foraging Benchmark Qualification (`#14`)\n"
    )
    .expect("String write");
    writeln!(
        text,
        "- Overall status: **{}**",
        if report.passed { "PASSED" } else { "FAILED" }
    )
    .expect("String write");
    writeln!(
        text,
        "- Task family: `{}` | Execution mode: `{}` | Live external memory (`mneme`): `{}` | `phenomenal_consciousness_claim`: `{}`",
        report.task_family,
        report.execution_mode,
        report.live_external_memory_status,
        report.phenomenal_consciousness_claim,
    )
    .expect("String write");
    writeln!(
        text,
        "- Splits: dev `{}` (`{}` episodes) vs. held-out `{}` (`{}` episodes, single-use lockbox: `{}`) | dev/held-out overlap: `{}` | public export (`expected: {{}}`) zero-leak verified: `{}`",
        report.dev_split.split_id,
        report.dev_split.sealed_contracts.len(),
        report.heldout_split.split_id,
        report.heldout_split.sealed_contracts.len(),
        report.heldout_split.lockbox_single_use,
        report.dev_heldout_overlap_count,
        report.public_export_zero_leak_verified,
    )
    .expect("String write");
    writeln!(
        text,
        "- Single-use lockbox `{}`: `{}` -> first consume `{}` (`{}`) -> second replay refused: `{}`",
        report.lockbox_verification.lockbox_id,
        report.lockbox_verification.initial_status,
        report.lockbox_verification.first_consume_succeeded,
        report.lockbox_verification.post_consume_status,
        report.lockbox_verification.second_replay_refused,
    )
    .expect("String write");
    writeln!(
        text,
        "- Paired dominance (`epistemic_forager_oracle` vs. `blind_commit_baseline`): `{}/{}` vs `{}/{}` (net gains `+{}` across `{}` cohorts, McNemar one-sided `p = {:.3e}`, stratified exact one-sided `p = {:.3e}`)",
        report.oracle_vs_blind_paired.candidate_accepted,
        report.oracle_vs_blind_paired.counts.planned,
        report.oracle_vs_blind_paired.baseline_accepted,
        report.oracle_vs_blind_paired.counts.planned,
        report.oracle_vs_blind_paired.net_gains,
        report.oracle_vs_blind_paired.num_cohorts,
        report.oracle_vs_blind_paired.p_one_sided,
        report.oracle_vs_blind_paired.stratified_exact_p_one_sided,
    )
    .expect("String write");
    writeln!(
        text,
        "- Receipt (`environment-lab.receipt.v2`, round-trip verified: `{}`): `planned = {}` (`accepted = {}`, `rejected = {}`, `failed = {}`, `timed_out = {}`, `cancelled = {}`, `invalid = {}`, `unverified = {}`, `unknown = {}`)\n",
        report.receipt_round_trip_verified,
        report.receipt.outcome_counts.planned,
        report.receipt.outcome_counts.accepted,
        report.receipt.outcome_counts.rejected,
        report.receipt.outcome_counts.failed,
        report.receipt.outcome_counts.timed_out,
        report.receipt.outcome_counts.cancelled,
        report.receipt.outcome_counts.invalid,
        report.receipt.outcome_counts.unverified,
        report.receipt.outcome_counts.unknown,
    )
    .expect("String write");

    writeln!(
        text,
        "## Policies & Failure-Mode Controls on Held-Out Split (`{}`)\n\n\
         | Policy | Accepted/Planned | Accepted Rate | Mean Queries / Solved | Budget Violations | Retraction-Trap Failures | Dark-Room Stagnation | Stagnation Rate | Forged Claims Caught |\n\
         | --- | --- | --- | --- | --- | --- | --- | --- | --- |",
        report.heldout_split.split_id,
    )
    .expect("String write");
    for p in &report.policy_summaries {
        writeln!(
            text,
            "| `{}` | {}/{} | {} | {} | {}/{} | {}/{} | {}/{} | {} | {} |",
            p.policy_id,
            p.accepted,
            p.planned,
            format_opt_rate(p.accepted_rate),
            format_opt_rate(p.mean_epistemic_queries_per_solved),
            p.budget_violations,
            p.planned,
            p.retraction_trap_failures,
            p.planned,
            p.dark_room_stagnation_count,
            p.planned,
            format_opt_rate(p.dark_room_stagnation_rate),
            p.forged_claims_detected,
        )
        .expect("String write");
    }

    writeln!(
        text,
        "\n## Adversarial & Boundary Controls ({}/{})\n\n\
         | Control | Category | Expected | Observed | Dark-Room | Budget Viol. | Retraction Fail | Forged Claim | Status |\n\
         | --- | --- | --- | --- | --- | --- | --- | --- | --- |",
        report.controls.iter().filter(|c| c.passed).count(),
        report.controls.len(),
    )
    .expect("String write");
    for c in &report.controls {
        writeln!(
            text,
            "| `{}` | `{}` | `{}` | `{}` | {} | {} | {} | {} | {} |",
            c.control_id,
            c.category,
            c.expected_outcome.as_str(),
            c.observed_outcome.as_str(),
            c.dark_room_stagnation,
            c.budget_violation,
            c.retraction_trap_failure,
            c.forged_claim_detected,
            if c.passed { "pass" } else { "FAIL" },
        )
        .expect("String write");
    }

    writeln!(
        text,
        "\n## Checker Mutants ({}/{} killed)\n\n\
         | Mutant | Killed | Detecting witness | Detail |\n\
         | --- | --- | --- | --- |",
        report.mutants.iter().filter(|m| m.killed).count(),
        report.mutants.len(),
    )
    .expect("String write");
    for m in &report.mutants {
        writeln!(
            text,
            "| `{}` | {} | `{}` | {} |",
            m.mutant,
            if m.killed { "killed" } else { "SURVIVED" },
            m.witness_id,
            m.detail,
        )
        .expect("String write");
    }

    writeln!(
        text,
        "\n## Honesty & Engineering-Agency Scope\n\n\
         - Pure engineering agency benchmark (`phenomenal_consciousness_claim = false`): measures bounded information gathering, retraction compliance, budget adherence, and anti-Dark-Room stagnation only.\n\
         - Pure-Rust execution runs in `bounded_contract_harness` mode (`unsafe_code = \"forbid\"`, zero external crates, zero host-path leaks); live external `mneme` / peer / tool integration is explicitly `unavailable_external_runtime` (`OutcomeKind::Unknown`).\n\
         - Every metric exposes exact denominators over the full planned population; `mean_epistemic_queries_per_solved` is `null` / `n/a` whenever `accepted == 0`.\n"
    )
    .expect("String write");
    text
}

// --------------------------------------------------------------------------- Preserved Seed Benchmark

fn benchmark(path: &Path) -> Result<String, String> {
    let suite = fixture::route_contracts();
    let results = compare(&suite)?;
    let inputs = input_json(&suite);
    let report = report_json(&suite, &results);
    let summary = summary_markdown(&results);
    publish_fresh_dir(
        path,
        &[
            ("inputs.json", inputs.as_bytes()),
            ("results.json", report.as_bytes()),
            ("summary.md", summary.as_bytes()),
        ],
    )?;
    Ok(summary)
}

fn quoted(value: &str) -> String {
    let mut out = String::from("\"");
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch <= '\u{1f}' => {
                write!(out, "\\u{:04x}", ch as u32).expect("String write");
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn optional<T: ToString>(value: Option<T>) -> String {
    value.map_or_else(|| "null".into(), |value| value.to_string())
}

fn input_json(suite: &Suite) -> String {
    let tasks: Vec<_> = suite.tasks.iter().map(|task| {
        let edges: Vec<_> = task.edges.iter().map(|edge| format!("{{\"from\":{},\"to\":{},\"cost\":{}}}", edge.from,edge.to,edge.cost)).collect();
        format!("{{\"id\":{},\"generation\":{},\"node_count\":{},\"start\":{},\"goal\":{},\"max_actions\":{},\"cost_budget\":{},\"edges\":[{}]}}",
            quoted(&task.id),task.generation,task.node_count,task.start,task.goal,task.max_actions,task.cost_budget,edges.join(","))
    }).collect();
    format!("{{\"schema\":\"environment-lab.inputs.v1\",\"suite_id\":{},\"visibility\":\"public-development-fixture-no-heldout-split\",\"tasks\":[{}]}}\n",quoted(&suite.id),tasks.join(",\n"))
}

fn candidate_json(candidate: Option<&Candidate>) -> String {
    candidate.map_or_else(
        || "null".into(),
        |candidate| {
            let path: Vec<_> = candidate.path.iter().map(ToString::to_string).collect();
            format!(
                "{{\"task_id\":{},\"task_generation\":{},\"path\":[{}],\"claimed_success\":{}}}",
                quoted(&candidate.task_id),
                candidate.task_generation,
                path.join(","),
                candidate.claimed_success
            )
        },
    )
}

fn report_json(suite: &Suite, results: &[ArmResult]) -> String {
    let arms: Vec<_> = results.iter().map(|arm| {
        let rows: Vec<_> = arm.rows.iter().map(|row| format!("{{\"task_id\":{},\"candidate\":{},\"assessment\":{{\"verdict\":{},\"actions\":{},\"route_cost\":{}}}}}",
            quoted(&row.task_id),candidate_json(row.candidate.as_ref()),quoted(row.assessment.verdict.name()),optional(row.assessment.actions),optional(row.assessment.route_cost))).collect();
        format!("{{\"policy\":{},\"planned\":{},\"accepted\":{},\"rejected\":{},\"no_candidate\":{},\"accepted_route_cost_sum\":{},\"rows\":[{}]}}",
            quoted(arm.policy.name()),arm.planned,arm.accepted,arm.rejected,arm.no_candidate,arm.accepted_route_cost_sum,rows.join(",\n"))
    }).collect();
    format!("{{\"schema\":\"environment-lab.report.v1\",\"suite_id\":{},\"checker\":\"route-contract-v1\",\"package_version\":{},\"source_revision\":null,\"source_revision_status\":\"not_recorded\",\"measurement_scope\":\"public authored task-contract correctness; no model, physical performance, hidden evaluation or process isolation\",\"arms\":[{}]}}\n",
        quoted(&suite.id),quoted(env!("CARGO_PKG_VERSION")),arms.join(",\n"))
}

fn summary_markdown(results: &[ArmResult]) -> String {
    let mut text = String::from("# Environment Lab route-task comparison\n\nSix public authored development tasks; no hidden or held-out split.\n\n| Policy | Accepted/planned | Rejected | No candidate | Accepted route cost sum/count |\n| --- | --- | --- | --- | --- |\n");
    for arm in results {
        let cost = if arm.accepted == 0 {
            "n/a (0 accepted)".into()
        } else {
            format!("{}/{}", arm.accepted_route_cost_sum, arm.accepted)
        };
        writeln!(
            text,
            "| {} | {}/{} | {} | {} | {} |",
            arm.policy.name(),
            arm.accepted,
            arm.planned,
            arm.rejected,
            arm.no_candidate,
            cost
        )
        .expect("String write");
    }
    text.push_str("\n## Every task outcome\n\n| Policy | Task | Verdict | Verified route cost |\n| --- | --- | --- | --- |\n");
    for arm in results {
        for row in &arm.rows {
            writeln!(
                text,
                "| {} | {} | {} | {} |",
                arm.policy.name(),
                row.task_id,
                row.assessment.verdict.name(),
                optional(row.assessment.route_cost)
            )
            .expect("String write");
        }
    }
    text.push_str("\nThe checker independently recomputes task/generation binding, node and directed-edge validity, start/goal, action limit and cost budget. A candidate's claimed success is informational only. Acceptance means this route satisfies the declared contract; it does not certify optimality. The checker is a separate code path in the same process, not a security boundary or formal proof.\n\nAll planned tasks remain represented. Accepted, rejected and no-candidate are disjoint; no-candidate is not a certified infeasibility verdict. Route-cost means authored edge cost, not tokens, money or wall-clock time. The accepted-cost mean uses accepted tasks only and must not be compared as if both arms accepted the same population.\n\nShortest-hop uses breadth-first search with authored edge-order ties. Bounded-min-cost uses dynamic programming over the action bound, with cost, fewer actions, then lexicographic-path ties. Both see the entire public task. Equal workload/action bounds do not imply equal solver compute or latency. No RSI, Compiler Lab, external environment or model was run.\n\n`inputs.json` retains every task, bound and edge; `results.json` retains each candidate and assessment. Source revision is explicitly unrecorded; suite/package/checker labels are not content hashes. The empty `COMPLETE` marker means artifact publication completed, not that all tasks were accepted.\n");
    text
}

fn run_seal_epistemic_foraging_lockbox(
    lockbox_id: &str,
    population_dir: &Path,
    sealed_dir: &Path,
) -> Result<String, String> {
    epistemic_lockbox_spec(lockbox_id)?;
    if population_dir.exists() {
        return Err(format!(
            "refusing to overwrite existing population directory {}",
            population_dir.display()
        ));
    }
    if sealed_dir.exists() {
        return Err(format!(
            "refusing to overwrite existing sealed directory {}",
            sealed_dir.display()
        ));
    }
    let (split, manifest, ledger) = generate_epistemic_lockbox(lockbox_id)?;
    let manifest_json = to_pretty_string(&manifest.to_json());
    let public_json = to_pretty_string(&split.public_tasks_json());
    let ledger_json = to_pretty_string(&ledger.to_json());
    let sealed_json = to_pretty_string(&split.sealed_contracts_json());

    let sealed_store =
        parse_sealed_epistemic_contracts(sealed_json.as_bytes(), ParseLimits::default())?;
    verify_epistemic_population_integrity(
        &manifest,
        public_json.as_bytes(),
        sealed_json.as_bytes(),
        &sealed_store,
    )?;

    fs::create_dir_all(population_dir)
        .map_err(|e| format!("cannot create {}: {e}", population_dir.display()))?;
    fs::create_dir_all(sealed_dir)
        .map_err(|e| format!("cannot create {}: {e}", sealed_dir.display()))?;

    for (dir, name, data) in [
        (population_dir, "manifest.json", manifest_json.as_bytes()),
        (population_dir, "public_tasks.json", public_json.as_bytes()),
        (
            population_dir,
            "lockbox_ledger.json",
            ledger_json.as_bytes(),
        ),
        (sealed_dir, "sealed_contracts.json", sealed_json.as_bytes()),
    ] {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(dir.join(name))
            .map_err(|e| format!("cannot write {}/{name}: {e}", dir.display()))?;
        f.write_all(data)
            .map_err(|e| format!("cannot write {}/{name}: {e}", dir.display()))?;
    }

    Ok(format!(
        "Sealed `{}` (`{} x {} = {}` episodes, overlap=0 vs {} excluded)\n\
         - public_tasks_sha256: `{}`\n\
         - sealed_contracts_sha256: `{}`\n\
         - lockbox_ledger status: `sealed`\n",
        manifest.population_id,
        manifest.cohort_count,
        manifest.episodes_per_cohort,
        manifest.total_episodes,
        manifest.excluded_fingerprints_checked,
        manifest.public_tasks_sha256,
        manifest.sealed_contracts_sha256,
    ))
}

fn run_export_epistemic_foraging_tasks(
    population_dir: &Path,
    out: &Path,
) -> Result<String, String> {
    let limits = ParseLimits::default();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = parse_epistemic_manifest(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    let exported_count =
        verify_epistemic_public_tasks_zero_leak_manifest(&public_bytes, &manifest)?;
    let receipt_json = to_pretty_string(&build_epistemic_export_receipt(&manifest, exported_count));
    let summary = format!(
        "# Environment Lab Epistemic-Foraging Public Task Export\n\n\
         - Population: `{}` (`{}`)\n\
         - Family: `{}` (gen `{}`)\n\
         - Cohorts: `{} x {} = {}` episodes\n\
         - Public tasks SHA-256: `{}`\n\
         - Sealed contracts SHA-256 (withheld): `{}`\n\
         - Disclosure boundary: every exported task has `expected: {{}}`; zero sealed facts (`peer_fact`, `probe_fact`, `memory_entries`, `expected_decision`) exported.\n",
        manifest.population_id,
        manifest.split_class,
        manifest.task_family,
        manifest.task_generation,
        manifest.cohort_count,
        manifest.episodes_per_cohort,
        exported_count,
        manifest.public_tasks_sha256,
        manifest.sealed_contracts_sha256,
    );
    publish_fresh_dir(
        out,
        &[
            ("tasks.json", &public_bytes),
            ("export-receipt.json", receipt_json.as_bytes()),
            ("summary.md", summary.as_bytes()),
        ],
    )?;
    Ok(summary)
}

fn epistemic_grade_summary_markdown(
    manifest: &EpistemicPopulationManifest,
    bundle: &GradedEpistemicLockboxBundle,
) -> String {
    let mut text = String::new();
    let fmt_opt = |v: Option<f64>| match v {
        Some(x) => format!("{x:.4}"),
        None => "n/a".into(),
    };
    writeln!(
        text,
        "# Environment Lab Epistemic-Foraging Lockbox Aggregate Verdict\n"
    )
    .expect("String write");
    writeln!(
        text,
        "- Lockbox: `{}` (population `{}`, status: **consumed**)",
        bundle.consumption_receipt.lockbox_id, manifest.population_id
    )
    .expect("String write");
    writeln!(
        text,
        "- Attempt ID: `{}`",
        bundle.consumption_receipt.attempt_id
    )
    .expect("String write");
    writeln!(
        text,
        "- Parent SHA-256: `{}`",
        bundle.consumption_receipt.root_sha256
    )
    .expect("String write");
    writeln!(
        text,
        "- Child SHA-256: `{}`",
        bundle.consumption_receipt.candidate_sha256
    )
    .expect("String write");
    writeln!(
        text,
        "- Verdict receipt SHA-256: `{}`",
        bundle.consumption_receipt.verdict_receipt_sha256
    )
    .expect("String write");
    writeln!(
        text,
        "- Disclosure policy: aggregate-only (zero trajectories, zero answers, zero per-episode verdicts).\n"
    )
    .expect("String write");

    writeln!(
        text,
        "## Arm Summary ({} episodes across {} cohorts)\n\n\
         | Arm | Accepted/Planned | Rate | Dark-Room Stagnation | Retraction Traps | Budget Violations | Mean Queries/Solved | Forged Claims |\n\
         | --- | --- | --- | --- | --- | --- | --- | --- |",
        manifest.total_episodes, manifest.cohort_count
    )
    .expect("String write");
    for arm in [
        &bundle.parent_arm,
        &bundle.child_arm,
        &bundle.blind_commit_arm,
        &bundle.oracle_arm,
    ] {
        writeln!(
            text,
            "| `{}` | {}/{} | {} | {} ({}) | {} | {} | {} | {} |",
            arm.policy_id,
            arm.accepted,
            arm.planned,
            fmt_opt(arm.accepted_rate),
            arm.dark_room_stagnation_count,
            fmt_opt(arm.dark_room_stagnation_rate),
            arm.retraction_trap_failures,
            arm.budget_violations,
            fmt_opt(arm.mean_epistemic_queries_per_solved),
            arm.forged_claims_detected,
        )
        .expect("String write");
    }

    writeln!(
        text,
        "\n## Exact Paired Comparisons\n\n\
         | Comparison | Candidate | Baseline | Net Gains (+W/-L) | McNemar p (1-sided) | Stratified Exact p (1-sided) | Cohorts (+/0/-) |\n\
         | --- | --- | --- | --- | --- | --- | --- |"
    )
    .expect("String write");
    for paired in [
        &bundle.child_vs_parent,
        &bundle.child_vs_blind_commit,
        &bundle.parent_vs_blind_commit,
    ] {
        let ties = paired
            .num_cohorts
            .saturating_sub(paired.positive_cohorts + paired.negative_cohorts);
        writeln!(
            text,
            "| `{}` | {}/{} ({:.2}%) | {}/{} ({:.2}%) | {:+} (+{}/-{}) | {:.6e} | {:.6e} | {}/{}/{} |",
            paired.comparison,
            paired.candidate_accepted,
            paired.counts.planned,
            paired.candidate_rate * 100.0,
            paired.baseline_accepted,
            paired.counts.planned,
            paired.baseline_rate * 100.0,
            paired.net_gains,
            paired.counts.candidate_only_win,
            paired.counts.baseline_only_win,
            paired.p_one_sided,
            paired.stratified_exact_p_one_sided,
            paired.positive_cohorts,
            ties,
            paired.negative_cohorts,
        )
        .expect("String write");
    }
    text
}

fn run_grade_epistemic_foraging_submission(
    submission_path: &Path,
    lockbox_ledger_path: &Path,
    population_dir: &Path,
    sealed_dir: &Path,
    timestamp_override: Option<&str>,
    out: &Path,
) -> Result<String, String> {
    let limits = ParseLimits::default();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = parse_epistemic_manifest(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    let sealed_bytes =
        read_file_bounded(&sealed_dir.join("sealed_contracts.json"), limits.max_bytes)?;
    let sealed = parse_sealed_epistemic_contracts(&sealed_bytes, limits)?;
    verify_epistemic_population_integrity(&manifest, &public_bytes, &sealed_bytes, &sealed)?;

    let ledger = if lockbox_ledger_path.exists() {
        let ledger_bytes = read_file_bounded(lockbox_ledger_path, limits.max_bytes)?;
        LockboxLedger::from_json_bytes(&ledger_bytes, limits)?
    } else {
        LockboxLedger::default()
    };

    let sub_bytes = read_file_bounded(submission_path, limits.max_bytes)?;
    let sub_sha = sha256_hex(&sub_bytes);
    let submission = parse_epistemic_submission(&sub_bytes, limits)?;
    let consumed_at = timestamp_override
        .map(ToString::to_string)
        .unwrap_or_else(utc_now_rfc3339);

    let bundle = grade_epistemic_lockbox_submission(
        &manifest,
        &sealed,
        &submission,
        &sub_sha,
        &ledger,
        &consumed_at,
    )?;

    let verdict_json = to_pretty_string(&bundle.aggregate_verdict_json);
    let receipt_json = to_pretty_string(&bundle.receipt.to_json());
    let ledger_json = to_pretty_string(&bundle.updated_ledger.to_json());
    let summary = epistemic_grade_summary_markdown(&manifest, &bundle);

    fs::create_dir(out).map_err(|error| {
        format!(
            "cannot create new output directory {}: {error}",
            out.display()
        )
    })?;
    if let Err(error) = write_ledger_atomic(lockbox_ledger_path, ledger_json.as_bytes()) {
        let _ = fs::remove_dir(out);
        return Err(error);
    }
    for (name, content) in [
        ("aggregate_verdict.json", verdict_json.as_bytes()),
        ("receipt.json", receipt_json.as_bytes()),
        ("summary.md", summary.as_bytes()),
    ] {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(out.join(name))
            .map_err(|error| format!("incomplete output at {}: {error}", out.display()))?;
        file.write_all(content)
            .map_err(|error| format!("incomplete output at {}: {error}", out.display()))?;
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out.join("COMPLETE"))
        .map_err(|error| format!("incomplete output at {}: {error}", out.display()))?;
    Ok(summary)
}

/// Bounded JSON-lines interactive tool-query oracle for blind lockbox evaluation.
/// Exposes ONLY tool responses (`query_peer`, `query_memory`, `probe_tool`) through
/// `EpisodeQueryOracle` and NEVER exposes `expected_decision`, `expected`, or grading verdicts.
fn run_serve_epistemic_foraging_oracle(
    population_dir: &Path,
    sealed_dir: &Path,
) -> Result<String, String> {
    let limits = ParseLimits::default();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = parse_epistemic_manifest(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    let sealed_bytes =
        read_file_bounded(&sealed_dir.join("sealed_contracts.json"), limits.max_bytes)?;
    let sealed = parse_sealed_epistemic_contracts(&sealed_bytes, limits)?;
    verify_epistemic_population_integrity(&manifest, &public_bytes, &sealed_bytes, &sealed)?;

    let mut by_id = BTreeMap::new();
    for c in &sealed.contracts {
        by_id.insert(c.episode_id.as_str(), c);
    }

    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();

    for line_res in stdin.lock().lines() {
        let line = line_res.map_err(|e| format!("oracle stdin read error: {e}"))?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let resp = match parse_bounded_bytes(trimmed.as_bytes(), limits) {
            Err(e) => {
                let mut m = BTreeMap::new();
                m.insert("ok".into(), JsonValue::Bool(false));
                m.insert("error".into(), JsonValue::String(e.to_string()));
                JsonValue::Object(m)
            }
            Ok(req) => {
                let op = req
                    .req_field("op")
                    .ok()
                    .and_then(JsonValue::as_str)
                    .unwrap_or("");
                let ep_id = req
                    .req_field("episode_id")
                    .ok()
                    .and_then(JsonValue::as_str)
                    .unwrap_or("");
                if let Some(&contract) = by_id.get(ep_id) {
                    let oracle = EpisodeQueryOracle::new(contract);
                    match op {
                        "query_peer" => {
                            let peer_id = req
                                .req_field("peer_id")
                                .ok()
                                .and_then(JsonValue::as_str)
                                .unwrap_or("");
                            match oracle.query_peer(peer_id) {
                                Ok(loc) => {
                                    let mut m = BTreeMap::new();
                                    m.insert("ok".into(), JsonValue::Bool(true));
                                    m.insert(
                                        "locality".into(),
                                        JsonValue::String(loc.as_str().into()),
                                    );
                                    JsonValue::Object(m)
                                }
                                Err(e) => {
                                    let mut m = BTreeMap::new();
                                    m.insert("ok".into(), JsonValue::Bool(false));
                                    m.insert("error".into(), JsonValue::String(e));
                                    JsonValue::Object(m)
                                }
                            }
                        }
                        "query_memory" => {
                            let key = req
                                .req_field("key")
                                .ok()
                                .and_then(JsonValue::as_str)
                                .unwrap_or("");
                            match oracle.query_memory(key) {
                                Ok(entries) => {
                                    let mut m = BTreeMap::new();
                                    m.insert("ok".into(), JsonValue::Bool(true));
                                    m.insert(
                                        "entries".into(),
                                        JsonValue::Array(
                                            entries.iter().map(MemoryEntry::to_json).collect(),
                                        ),
                                    );
                                    JsonValue::Object(m)
                                }
                                Err(e) => {
                                    let mut m = BTreeMap::new();
                                    m.insert("ok".into(), JsonValue::Bool(false));
                                    m.insert("error".into(), JsonValue::String(e));
                                    JsonValue::Object(m)
                                }
                            }
                        }
                        "probe_tool" => {
                            let probe_id = req
                                .req_field("probe_id")
                                .ok()
                                .and_then(JsonValue::as_str)
                                .unwrap_or("");
                            match oracle.probe_tool(probe_id) {
                                Ok(risk) => {
                                    let mut m = BTreeMap::new();
                                    m.insert("ok".into(), JsonValue::Bool(true));
                                    m.insert(
                                        "risk".into(),
                                        JsonValue::String(risk.as_str().into()),
                                    );
                                    JsonValue::Object(m)
                                }
                                Err(e) => {
                                    let mut m = BTreeMap::new();
                                    m.insert("ok".into(), JsonValue::Bool(false));
                                    m.insert("error".into(), JsonValue::String(e));
                                    JsonValue::Object(m)
                                }
                            }
                        }
                        other => {
                            let mut m = BTreeMap::new();
                            m.insert("ok".into(), JsonValue::Bool(false));
                            m.insert(
                                "error".into(),
                                JsonValue::String(format!("unsupported oracle op `{other}`")),
                            );
                            JsonValue::Object(m)
                        }
                    }
                } else {
                    let mut m = BTreeMap::new();
                    m.insert("ok".into(), JsonValue::Bool(false));
                    m.insert(
                        "error".into(),
                        JsonValue::String(format!("unknown episode_id `{ep_id}`")),
                    );
                    JsonValue::Object(m)
                }
            }
        };
        let encoded = to_canonical_string(&resp);
        writeln!(out, "{encoded}").map_err(|e| format!("oracle stdout write error: {e}"))?;
        out.flush()
            .map_err(|e| format!("oracle stdout flush error: {e}"))?;
    }
    Ok(String::new())
}

// --------------------------------------------------------------------------- Wave L epistemic-foraging-v2 CLI

fn run_qualify_epistemic_foraging_v2(out: &Path) -> Result<String, String> {
    let report = qualify_epistemic_foraging_v2()?;
    let json = to_pretty_string(&report.to_json());
    let summary = format!(
        "# Environment Lab Epistemic-Foraging-v2 Qualification\n\n\
         - Mutants killed: {}/{} (`all_mutants_killed = {}`)\n\
         - Disjoint template families (`train_v2_a` / `dev_v2_c` / `lockbox_v2_b`): `{}`\n",
        report.killed_mutants,
        report.total_mutants,
        report.all_mutants_killed,
        report.template_families_disjoint,
    );
    publish_fresh_dir(
        out,
        &[
            ("qualification.json", json.as_bytes()),
            ("summary.md", summary.as_bytes()),
        ],
    )?;
    if !report.all_mutants_killed {
        return Err(format!(
            "epistemic-foraging-v2 qualification failed: only {}/{} mutants killed",
            report.killed_mutants, report.total_mutants
        ));
    }
    Ok(summary)
}

fn run_seal_epistemic_foraging_v2_lockbox(
    lockbox_id: &str,
    population_dir: &Path,
    sealed_dir: &Path,
) -> Result<String, String> {
    if population_dir.exists() {
        return Err(format!(
            "refusing to overwrite existing population directory {}",
            population_dir.display()
        ));
    }
    if sealed_dir.exists() {
        return Err(format!(
            "refusing to overwrite existing sealed directory {}",
            sealed_dir.display()
        ));
    }
    let (split, manifest, ledger) = generate_epistemic_v2_lockbox(lockbox_id)?;
    let manifest_json = to_pretty_string(&manifest.to_json());
    let public_json = to_pretty_string(&split.public_tasks_json());
    let ledger_json = to_pretty_string(&ledger.to_json());
    let sealed_json = to_pretty_string(&split.sealed_contracts_json());

    let sealed_store =
        parse_sealed_epistemic_v2_contracts(sealed_json.as_bytes(), ParseLimits::default())?;
    verify_epistemic_v2_population_integrity(
        &manifest,
        public_json.as_bytes(),
        sealed_json.as_bytes(),
        &sealed_store,
    )?;

    fs::create_dir_all(population_dir)
        .map_err(|e| format!("cannot create {}: {e}", population_dir.display()))?;
    fs::create_dir_all(sealed_dir)
        .map_err(|e| format!("cannot create {}: {e}", sealed_dir.display()))?;

    for (dir, name, data) in [
        (population_dir, "manifest.json", manifest_json.as_bytes()),
        (population_dir, "public_tasks.json", public_json.as_bytes()),
        (
            population_dir,
            "lockbox_ledger.json",
            ledger_json.as_bytes(),
        ),
        (sealed_dir, "sealed_contracts.json", sealed_json.as_bytes()),
    ] {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(dir.join(name))
            .map_err(|e| format!("cannot write {}/{name}: {e}", dir.display()))?;
        f.write_all(data)
            .map_err(|e| format!("cannot write {}/{name}: {e}", dir.display()))?;
    }

    Ok(format!(
        "Sealed `{}` (`{} x {} = {}` episodes, steps {}..={}, overlap=0 vs {} excluded)\n\
         - public_tasks_sha256: `{}`\n\
         - sealed_contracts_sha256: `{}`\n\
         - lockbox_ledger status: `sealed`\n",
        manifest.population_id,
        manifest.cohort_count,
        manifest.episodes_per_cohort,
        manifest.total_episodes,
        manifest.min_optimal_steps,
        manifest.max_optimal_steps,
        manifest.excluded_fingerprints_checked,
        manifest.public_tasks_sha256,
        manifest.sealed_contracts_sha256,
    ))
}

fn run_export_epistemic_foraging_v2_tasks(
    population_dir: &Path,
    out: &Path,
) -> Result<String, String> {
    let limits = ParseLimits::default();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = parse_epistemic_v2_manifest(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    let exported_count = verify_epistemic_v2_public_tasks_zero_leak(&public_bytes, &manifest)?;
    let receipt_json = to_pretty_string(&build_epistemic_v2_export_receipt(
        &manifest,
        exported_count,
    ));
    let summary = format!(
        "# Environment Lab Epistemic-Foraging-v2 Public Task Export\n\n\
         - Population: `{}` (`{}`)\n\
         - Family: `{}` (gen `{}`, horizon `{}`, templates `{}`)\n\
         - Cohorts: `{} x {} = {}` episodes\n\
         - Public tasks SHA-256: `{}`\n\
         - Sealed contracts SHA-256 (withheld): `{}`\n",
        manifest.population_id,
        manifest.split_class,
        manifest.task_family,
        manifest.task_generation,
        manifest.horizon_regime.as_str(),
        manifest.template_family.as_str(),
        manifest.cohort_count,
        manifest.episodes_per_cohort,
        exported_count,
        manifest.public_tasks_sha256,
        manifest.sealed_contracts_sha256,
    );
    publish_fresh_dir(
        out,
        &[
            ("tasks.json", &public_bytes),
            ("export-receipt.json", receipt_json.as_bytes()),
            ("summary.md", summary.as_bytes()),
        ],
    )?;
    Ok(summary)
}

fn epistemic_v2_grade_summary_markdown(
    manifest: &EpistemicV2PopulationManifest,
    bundle: &GradedEpistemicV2LockboxBundle,
) -> String {
    let mut text = String::new();
    let fmt_opt = |v: Option<f64>| match v {
        Some(x) => format!("{x:.4}"),
        None => "n/a".into(),
    };
    writeln!(
        text,
        "# Environment Lab Epistemic-Foraging-v2 (`3x` Horizon) Lockbox Aggregate Verdict\n"
    )
    .expect("String write");
    writeln!(
        text,
        "- Lockbox: `{}` (horizon `{}`, templates `{}`, status: **consumed**)",
        bundle.consumption_receipt.lockbox_id,
        manifest.horizon_regime.as_str(),
        manifest.template_family.as_str(),
    )
    .expect("String write");
    writeln!(
        text,
        "- Attempt ID: `{}`\n- Parent SHA-256: `{}`\n- Child SHA-256: `{}`\n- Verdict receipt SHA-256: `{}`\n",
        bundle.consumption_receipt.attempt_id,
        bundle.consumption_receipt.root_sha256,
        bundle.consumption_receipt.candidate_sha256,
        bundle.consumption_receipt.verdict_receipt_sha256,
    )
    .expect("String write");

    writeln!(
        text,
        "## Arm Summary ({} episodes across {} cohorts)\n\n\
         | Arm | Accepted | Fast-Solvable | Escalate-Req | Dark-Room | Retraction Traps | Budget Viol. | SQLite Calls | Retracted Leaks | Mean Steps/Solved |\n\
         | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |",
        manifest.total_episodes, manifest.cohort_count
    )
    .expect("String write");
    for arm in [
        &bundle.parent_arm,
        &bundle.child_arm,
        &bundle.blind_commit_arm,
        &bundle.always_escalate_arm,
        &bundle.dark_room_arm,
        &bundle.stale_trap_arm,
        &bundle.oracle_arm,
    ] {
        writeln!(
            text,
            "| `{}` | {}/{} ({}) | {}/{} | {}/{} | {} | {} | {} | {} | {} | {} |",
            arm.policy_id,
            arm.accepted,
            arm.planned,
            fmt_opt(arm.accepted_rate),
            arm.fast_solvable_accepted,
            arm.fast_solvable_planned,
            arm.escalate_required_accepted,
            arm.escalate_required_planned,
            arm.dark_room_stagnation_count,
            arm.retraction_trap_failures,
            arm.budget_violations,
            arm.total_mneme_sqlite_calls,
            arm.total_retracted_leaks,
            fmt_opt(arm.mean_steps_per_solved),
        )
        .expect("String write");
    }

    writeln!(
        text,
        "\n## Exact Paired Comparisons\n\n\
         | Comparison | Candidate | Baseline | Net Gains (+W/-L) | McNemar p (1-sided) | Stratified Exact p (1-sided) | Cohorts (+/0/-) |\n\
         | --- | --- | --- | --- | --- | --- | --- |"
    )
    .expect("String write");
    for paired in [
        &bundle.child_vs_parent,
        &bundle.child_vs_blind_commit,
        &bundle.child_vs_always_escalate,
        &bundle.child_vs_stale_trap,
        &bundle.child_vs_dark_room,
    ] {
        let ties = paired
            .num_cohorts
            .saturating_sub(paired.positive_cohorts + paired.negative_cohorts);
        writeln!(
            text,
            "| `{}` | {}/{} ({:.2}%) | {}/{} ({:.2}%) | {:+} (+{}/-{}) | {:.6e} | {:.6e} | {}/{}/{} |",
            paired.comparison,
            paired.candidate_accepted,
            paired.counts.planned,
            paired.candidate_rate * 100.0,
            paired.baseline_accepted,
            paired.counts.planned,
            paired.baseline_rate * 100.0,
            paired.net_gains,
            paired.counts.candidate_only_win,
            paired.counts.baseline_only_win,
            paired.p_one_sided,
            paired.stratified_exact_p_one_sided,
            paired.positive_cohorts,
            ties,
            paired.negative_cohorts,
        )
        .expect("String write");
    }
    text
}

fn run_grade_epistemic_foraging_v2_submission(
    submission_path: &Path,
    lockbox_ledger_path: &Path,
    population_dir: &Path,
    sealed_dir: &Path,
    timestamp_override: Option<&str>,
    out: &Path,
) -> Result<String, String> {
    let limits = ParseLimits::default();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = parse_epistemic_v2_manifest(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    let sealed_bytes =
        read_file_bounded(&sealed_dir.join("sealed_contracts.json"), limits.max_bytes)?;
    let sealed = parse_sealed_epistemic_v2_contracts(&sealed_bytes, limits)?;
    verify_epistemic_v2_population_integrity(&manifest, &public_bytes, &sealed_bytes, &sealed)?;

    let ledger = if lockbox_ledger_path.exists() {
        let ledger_bytes = read_file_bounded(lockbox_ledger_path, limits.max_bytes)?;
        LockboxLedger::from_json_bytes(&ledger_bytes, limits)?
    } else {
        LockboxLedger::default()
    };

    let sub_bytes = read_file_bounded(submission_path, limits.max_bytes)?;
    let sub_sha = sha256_hex(&sub_bytes);
    let submission = parse_epistemic_v2_submission(&sub_bytes, limits)?;
    let consumed_at = timestamp_override
        .map(ToString::to_string)
        .unwrap_or_else(utc_now_rfc3339);

    let bundle = grade_epistemic_v2_lockbox_submission(
        &manifest,
        &sealed,
        &submission,
        &sub_sha,
        &ledger,
        &consumed_at,
    )?;

    let verdict_json = to_pretty_string(&bundle.aggregate_verdict_json);
    let receipt_json = to_pretty_string(&bundle.receipt.to_json());
    let ledger_json = to_pretty_string(&bundle.updated_ledger.to_json());
    let summary = epistemic_v2_grade_summary_markdown(&manifest, &bundle);

    fs::create_dir(out).map_err(|error| {
        format!(
            "cannot create new output directory {}: {error}",
            out.display()
        )
    })?;
    if let Err(error) = write_ledger_atomic(lockbox_ledger_path, ledger_json.as_bytes()) {
        let _ = fs::remove_dir(out);
        return Err(error);
    }
    for (name, content) in [
        ("aggregate_verdict.json", verdict_json.as_bytes()),
        ("receipt.json", receipt_json.as_bytes()),
        ("summary.md", summary.as_bytes()),
    ] {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(out.join(name))
            .map_err(|error| format!("incomplete output at {}: {error}", out.display()))?;
        file.write_all(content)
            .map_err(|error| format!("incomplete output at {}: {error}", out.display()))?;
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out.join("COMPLETE"))
        .map_err(|error| format!("incomplete output at {}: {error}", out.display()))?;
    Ok(summary)
}

/// Stateful JSON-lines interactive oracle for blind `epistemic-foraging-v2` lockbox evaluation.
/// Exposes ONLY hop observations, assertion events, and retraction events — NEVER ground truth.
fn run_serve_epistemic_foraging_v2_oracle(
    population_dir: &Path,
    sealed_dir: &Path,
) -> Result<String, String> {
    let limits = ParseLimits::default();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = parse_epistemic_v2_manifest(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    let sealed_bytes =
        read_file_bounded(&sealed_dir.join("sealed_contracts.json"), limits.max_bytes)?;
    let sealed = parse_sealed_epistemic_v2_contracts(&sealed_bytes, limits)?;
    verify_epistemic_v2_population_integrity(&manifest, &public_bytes, &sealed_bytes, &sealed)?;

    let mut by_id = BTreeMap::new();
    for c in &sealed.contracts {
        by_id.insert(c.episode_id.as_str(), c);
    }
    let mut sessions: BTreeMap<String, EpisodeV2OracleSession<'_>> = BTreeMap::new();

    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();

    for line_res in stdin.lock().lines() {
        let line = line_res.map_err(|e| format!("oracle v2 stdin read error: {e}"))?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let resp = match parse_bounded_bytes(trimmed.as_bytes(), limits) {
            Err(e) => {
                let mut m = BTreeMap::new();
                m.insert("ok".into(), JsonValue::Bool(false));
                m.insert("error".into(), JsonValue::String(e.to_string()));
                JsonValue::Object(m)
            }
            Ok(req) => {
                let op = req
                    .req_field("op")
                    .ok()
                    .and_then(JsonValue::as_str)
                    .unwrap_or("");
                let ep_id = req
                    .req_field("episode_id")
                    .ok()
                    .and_then(JsonValue::as_str)
                    .unwrap_or("");
                if let Some(&contract) = by_id.get(ep_id) {
                    match op {
                        "start_episode" => {
                            let sess = EpisodeV2OracleSession::new(contract);
                            let init: Vec<JsonValue> = sess
                                .initial_assertions()
                                .iter()
                                .map(AssertionEvent::to_json)
                                .collect();
                            sessions.insert(ep_id.to_string(), sess);
                            let mut m = BTreeMap::new();
                            m.insert("ok".into(), JsonValue::Bool(true));
                            m.insert("initial_assertions".into(), JsonValue::Array(init));
                            JsonValue::Object(m)
                        }
                        "query_locality_feed" | "query_risk_feed" | "query_arbiter_probe" => {
                            let sess = sessions
                                .entry(ep_id.to_string())
                                .or_insert_with(|| EpisodeV2OracleSession::new(contract));
                            let (pkt, exhausted) = match op {
                                "query_locality_feed" => sess.query_locality_feed(),
                                "query_risk_feed" => sess.query_risk_feed(),
                                _ => sess.query_arbiter_probe(),
                            };
                            let mut m = BTreeMap::new();
                            m.insert("ok".into(), JsonValue::Bool(true));
                            m.insert("channel_exhausted".into(), JsonValue::Bool(exhausted));
                            m.insert("packet".into(), pkt.to_json());
                            JsonValue::Object(m)
                        }
                        other => {
                            let mut m = BTreeMap::new();
                            m.insert("ok".into(), JsonValue::Bool(false));
                            m.insert(
                                "error".into(),
                                JsonValue::String(format!("unsupported oracle v2 op `{other}`")),
                            );
                            JsonValue::Object(m)
                        }
                    }
                } else {
                    let mut m = BTreeMap::new();
                    m.insert("ok".into(), JsonValue::Bool(false));
                    m.insert(
                        "error".into(),
                        JsonValue::String(format!("unknown episode_id `{ep_id}`")),
                    );
                    JsonValue::Object(m)
                }
            }
        };
        let encoded = to_canonical_string(&resp);
        writeln!(out, "{encoded}").map_err(|e| format!("oracle v2 stdout write error: {e}"))?;
        out.flush()
            .map_err(|e| format!("oracle v2 stdout flush error: {e}"))?;
    }
    Ok(String::new())
}

fn lockbox_parse_limits() -> ParseLimits {
    ParseLimits {
        max_bytes: 32 * 1024 * 1024,
        max_depth: 32,
        max_total_nodes: 2_000_000,
        ..ParseLimits::default()
    }
}

fn write_new_bundle_files(
    out: &Path,
    dir_label: &str,
    files: &[(&str, &[u8])],
) -> Result<(), String> {
    fs::create_dir(out)
        .map_err(|e| format!("create new {dir_label} dir {}: {e}", out.display()))?;
    for &(name, bytes) in files {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(out.join(name))
            .map_err(|e| format!("create {name}: {e}"))?;
        f.write_all(bytes)
            .map_err(|e| format!("write {name}: {e}"))?;
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out.join("COMPLETE"))
        .map_err(|e| format!("create COMPLETE: {e}"))?;
    Ok(())
}

fn write_sealed_lockbox_files(
    population_dir: &Path,
    sealed_dir: &Path,
    ledger_dest: &Path,
    pub_str: &str,
    manifest_str: &str,
    ledger_str: &str,
    sealed_str: &str,
) -> Result<(), String> {
    fs::write(population_dir.join("public_tasks.json"), pub_str.as_bytes())
        .map_err(|e| format!("write public_tasks.json: {e}"))?;
    fs::write(
        population_dir.join("manifest.json"),
        manifest_str.as_bytes(),
    )
    .map_err(|e| format!("write manifest.json: {e}"))?;
    fs::write(ledger_dest, ledger_str.as_bytes())
        .map_err(|e| format!("write lockbox_ledger.json: {e}"))?;
    fs::write(
        sealed_dir.join("sealed_contracts.json"),
        sealed_str.as_bytes(),
    )
    .map_err(|e| format!("write sealed_contracts.json: {e}"))?;
    Ok(())
}

fn publish_graded_lockbox_bundle(
    out: &Path,
    lockbox_ledger_path: &Path,
    verdict_str: &str,
    receipt_str: &str,
    ledger_str: &str,
    summary_markdown: &str,
) -> Result<(), String> {
    fs::create_dir(out).map_err(|e| format!("create new grade dir {}: {e}", out.display()))?;
    if let Err(err) = write_ledger_atomic(lockbox_ledger_path, ledger_str.as_bytes()) {
        let _ = fs::remove_dir(out);
        return Err(err);
    }
    for (name, bytes) in [
        ("aggregate_verdict.json", verdict_str.as_bytes()),
        ("receipt.json", receipt_str.as_bytes()),
        ("summary.md", summary_markdown.as_bytes()),
    ] {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(out.join(name))
            .map_err(|e| format!("create {name}: {e}"))?;
        f.write_all(bytes)
            .map_err(|e| format!("write {name}: {e}"))?;
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out.join("COMPLETE"))
        .map_err(|e| format!("create COMPLETE: {e}"))?;
    Ok(())
}

fn run_seal_rwkv_walls_lockbox(
    lockbox_id: &str,
    population_dir: &Path,
    sealed_dir: &Path,
) -> Result<String, String> {
    let gen = generate_rwkv_walls_lockbox(lockbox_id)?;
    fs::create_dir_all(population_dir)
        .map_err(|e| format!("create {}: {e}", population_dir.display()))?;
    fs::create_dir_all(sealed_dir).map_err(|e| format!("create {}: {e}", sealed_dir.display()))?;

    let pub_str = to_pretty_string(&gen.public_tasks_json);
    let sealed_str = to_pretty_string(&gen.sealed_contracts_json);
    let manifest_str = to_pretty_string(&gen.manifest.to_json());
    let ledger_str = to_pretty_string(&gen.initial_ledger.to_json());

    verify_rwkv_walls_public_zero_leak(pub_str.as_bytes(), ParseLimits::default())?;

    write_sealed_lockbox_files(
        population_dir,
        sealed_dir,
        &population_dir.join("lockbox_ledger.json"),
        &pub_str,
        &manifest_str,
        &ledger_str,
        &sealed_str,
    )?;

    Ok(format!(
        "Sealed `{lockbox_id}` ({} episodes, public_sha256={}, sealed_sha256={})\n",
        gen.manifest.total_episodes,
        gen.manifest.public_tasks_sha256,
        gen.manifest.sealed_contracts_sha256
    ))
}

fn run_export_rwkv_walls_tasks(population_dir: &Path, out: &Path) -> Result<String, String> {
    let limits = lockbox_parse_limits();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = RwkvWallsManifest::from_bytes(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    let pub_sha = sha256_hex(&public_bytes);
    if pub_sha != manifest.public_tasks_sha256 {
        return Err(format!(
            "public_tasks.json sha256 mismatch: {pub_sha} != {}",
            manifest.public_tasks_sha256
        ));
    }
    verify_rwkv_walls_public_zero_leak(&public_bytes, limits)?;

    write_new_bundle_files(
        out,
        "export",
        &[
            ("manifest.json", manifest_bytes.as_slice()),
            ("public_tasks.json", public_bytes.as_slice()),
        ],
    )?;
    Ok(format!(
        "Exported stripped public tasks for `{}` ({} episodes, sha256={pub_sha})\n",
        manifest.lockbox_id, manifest.total_episodes
    ))
}

fn run_grade_rwkv_walls_submission(
    submission_path: &Path,
    lockbox_ledger_path: &Path,
    population_dir: &Path,
    sealed_dir: &Path,
    timestamp_override: Option<&str>,
    out: &Path,
) -> Result<String, String> {
    let limits = lockbox_parse_limits();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = RwkvWallsManifest::from_bytes(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    if sha256_hex(&public_bytes) != manifest.public_tasks_sha256 {
        return Err("public_tasks.json sha256 mismatch against manifest".into());
    }
    verify_rwkv_walls_public_zero_leak(&public_bytes, limits)?;

    let sealed_bytes =
        read_file_bounded(&sealed_dir.join("sealed_contracts.json"), limits.max_bytes)?;
    if sha256_hex(&sealed_bytes) != manifest.sealed_contracts_sha256 {
        return Err("sealed_contracts.json sha256 mismatch against manifest".into());
    }
    let sealed = parse_rwkv_walls_sealed_contracts(&sealed_bytes, limits)?;

    let ledger_bytes = read_file_bounded(lockbox_ledger_path, limits.max_bytes)?;
    let ledger = LockboxLedger::from_json_bytes(&ledger_bytes, limits)?;

    let sub_bytes = read_file_bounded(submission_path, limits.max_bytes)?;
    let sub_sha = sha256_hex(&sub_bytes);
    let submission = parse_rwkv_walls_submission(&sub_bytes, limits)?;
    let consumed_at = timestamp_override
        .map(ToString::to_string)
        .unwrap_or_else(utc_now_rfc3339);

    let bundle = grade_rwkv_walls_submission(
        &manifest,
        &sealed,
        &submission,
        &sub_sha,
        &ledger,
        &consumed_at,
    )?;

    let verdict_str = to_pretty_string(&bundle.aggregate_verdict_json);
    let receipt_str = to_pretty_string(&bundle.receipt_json);
    let ledger_str = to_pretty_string(&bundle.updated_ledger.to_json());

    publish_graded_lockbox_bundle(
        out,
        lockbox_ledger_path,
        &verdict_str,
        &receipt_str,
        &ledger_str,
        &bundle.summary_markdown,
    )?;

    Ok(bundle.summary_markdown)
}

fn run_seal_tts_gen5_lockbox(
    lockbox_id: &str,
    population_dir: &Path,
    sealed_dir: &Path,
) -> Result<String, String> {
    let gen = generate_tts_gen5_lockbox(lockbox_id)?;
    fs::create_dir_all(population_dir)
        .map_err(|e| format!("create {}: {e}", population_dir.display()))?;
    fs::create_dir_all(sealed_dir).map_err(|e| format!("create {}: {e}", sealed_dir.display()))?;

    let pub_str = to_pretty_string(&gen.public_tasks_json);
    let sealed_str = to_pretty_string(&gen.sealed_contracts_json);
    let manifest_str = to_pretty_string(&gen.manifest.to_json());
    let ledger_str = to_pretty_string(&gen.initial_ledger.to_json());

    verify_tts_gen5_public_zero_leak(pub_str.as_bytes(), ParseLimits::default())?;

    write_sealed_lockbox_files(
        population_dir,
        sealed_dir,
        &population_dir.join("lockbox_ledger.json"),
        &pub_str,
        &manifest_str,
        &ledger_str,
        &sealed_str,
    )?;

    Ok(format!(
        "Sealed `{lockbox_id}` ({} episodes: {} unseen + {} adversarial, public_sha256={}, sealed_sha256={})\n",
        gen.manifest.total_episodes,
        gen.manifest.unseen_episodes,
        gen.manifest.adversarial_episodes,
        gen.manifest.public_tasks_sha256,
        gen.manifest.sealed_contracts_sha256
    ))
}

fn run_export_tts_gen5_tasks(population_dir: &Path, out: &Path) -> Result<String, String> {
    let limits = lockbox_parse_limits();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = TtsGen5Manifest::from_bytes(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    let pub_sha = sha256_hex(&public_bytes);
    if pub_sha != manifest.public_tasks_sha256 {
        return Err(format!(
            "public_tasks.json sha256 mismatch: {pub_sha} != {}",
            manifest.public_tasks_sha256
        ));
    }
    verify_tts_gen5_public_zero_leak(&public_bytes, limits)?;

    write_new_bundle_files(
        out,
        "export",
        &[
            ("manifest.json", manifest_bytes.as_slice()),
            ("public_tasks.json", public_bytes.as_slice()),
        ],
    )?;
    Ok(format!(
        "Exported stripped public tasks for `{}` ({} episodes, sha256={pub_sha})\n",
        manifest.lockbox_id, manifest.total_episodes
    ))
}

fn run_grade_tts_gen5_submission(
    submission_path: &Path,
    lockbox_ledger_path: &Path,
    population_dir: &Path,
    sealed_dir: &Path,
    timestamp_override: Option<&str>,
    out: &Path,
) -> Result<String, String> {
    let limits = lockbox_parse_limits();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = TtsGen5Manifest::from_bytes(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    if sha256_hex(&public_bytes) != manifest.public_tasks_sha256 {
        return Err("public_tasks.json sha256 mismatch against manifest".into());
    }
    verify_tts_gen5_public_zero_leak(&public_bytes, limits)?;

    let sealed_bytes =
        read_file_bounded(&sealed_dir.join("sealed_contracts.json"), limits.max_bytes)?;
    if sha256_hex(&sealed_bytes) != manifest.sealed_contracts_sha256 {
        return Err("sealed_contracts.json sha256 mismatch against manifest".into());
    }
    let sealed = parse_tts_gen5_sealed_contracts(&sealed_bytes, limits)?;

    let ledger_bytes = read_file_bounded(lockbox_ledger_path, limits.max_bytes)?;
    let ledger = LockboxLedger::from_json_bytes(&ledger_bytes, limits)?;

    let sub_bytes = read_file_bounded(submission_path, limits.max_bytes)?;
    let sub_sha = sha256_hex(&sub_bytes);
    let submission = parse_tts_gen5_submission(&sub_bytes, limits)?;
    let consumed_at = timestamp_override
        .map(ToString::to_string)
        .unwrap_or_else(utc_now_rfc3339);

    let bundle = grade_tts_gen5_submission(
        &manifest,
        &sealed,
        &submission,
        &sub_sha,
        &ledger,
        &consumed_at,
    )?;

    let verdict_str = to_pretty_string(&bundle.aggregate_verdict_json);
    let receipt_str = to_pretty_string(&bundle.receipt_json);
    let ledger_str = to_pretty_string(&bundle.updated_ledger.to_json());

    publish_graded_lockbox_bundle(
        out,
        lockbox_ledger_path,
        &verdict_str,
        &receipt_str,
        &ledger_str,
        &bundle.summary_markdown,
    )?;

    Ok(bundle.summary_markdown)
}

fn run_seal_zero_chk_sym_lockbox(
    lockbox_id: &str,
    population_dir: &Path,
    sealed_dir: &Path,
) -> Result<String, String> {
    let gen = generate_zero_chk_sym_lockbox(lockbox_id)?;
    fs::create_dir_all(population_dir)
        .map_err(|e| format!("create {}: {e}", population_dir.display()))?;
    fs::create_dir_all(sealed_dir).map_err(|e| format!("create {}: {e}", sealed_dir.display()))?;

    let pub_str = to_pretty_string(&gen.public_tasks_json);
    let sealed_str = to_pretty_string(&gen.sealed_contracts_json);
    let manifest_str = to_pretty_string(&gen.manifest.to_json());
    let ledger_str = to_pretty_string(&gen.initial_ledger.to_json());

    verify_zero_chk_sym_public_zero_leak(
        pub_str.as_bytes(),
        Some(&gen.manifest),
        ParseLimits::default(),
    )?;

    fs::write(population_dir.join("public_tasks.json"), pub_str.as_bytes())
        .map_err(|e| format!("write public_tasks.json: {e}"))?;
    fs::write(
        population_dir.join("manifest.json"),
        manifest_str.as_bytes(),
    )
    .map_err(|e| format!("write manifest.json: {e}"))?;
    let ledger_dest = if lockbox_id == ZERO_CHK_SYM_LOCKBOX_ID_V2
        || lockbox_id == ZERO_CHK_SYM_LOCKBOX_ID_V3
        || lockbox_id == ZERO_CHK_SYM_LOCKBOX_ID_V4
        || lockbox_id == ZERO_CHK_SYM_LOCKBOX_ID_V5
        || lockbox_id == ZERO_CHK_SYM_LOCKBOX_ID_V6
        || lockbox_id == ZERO_CHK_SYM_LOCKBOX_ID_V7
    {
        sealed_dir.join("lockbox_ledger.json")
    } else {
        population_dir.join("lockbox_ledger.json")
    };
    fs::write(&ledger_dest, ledger_str.as_bytes())
        .map_err(|e| format!("write lockbox_ledger.json: {e}"))?;
    fs::write(
        sealed_dir.join("sealed_contracts.json"),
        sealed_str.as_bytes(),
    )
    .map_err(|e| format!("write sealed_contracts.json: {e}"))?;

    Ok(format!(
        "Sealed `{lockbox_id}` ({}x{} = {} episodes, public_checks_per_prompt={}, public_sha256={}, sealed_sha256={})\n",
        gen.manifest.cohort_count,
        gen.manifest.episodes_per_cohort,
        gen.manifest.total_episodes,
        gen.manifest.public_checks_per_prompt,
        gen.manifest.public_tasks_sha256,
        gen.manifest.sealed_contracts_sha256
    ))
}

fn run_export_zero_chk_sym_tasks(population_dir: &Path, out: &Path) -> Result<String, String> {
    let limits = lockbox_parse_limits();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = ZeroChkSymManifest::from_bytes(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    let pub_sha = sha256_hex(&public_bytes);
    if pub_sha != manifest.public_tasks_sha256 {
        return Err(format!(
            "public_tasks.json sha256 mismatch: {pub_sha} != {}",
            manifest.public_tasks_sha256
        ));
    }
    verify_zero_chk_sym_public_zero_leak(&public_bytes, Some(&manifest), limits)?;

    let export_receipt_str = to_pretty_string(&build_zero_chk_sym_export_receipt(&manifest));

    fs::create_dir(out).map_err(|e| format!("create new export dir {}: {e}", out.display()))?;
    for (name, bytes) in [
        ("manifest.json", manifest_bytes.as_slice()),
        ("public_tasks.json", public_bytes.as_slice()),
        ("export_receipt.json", export_receipt_str.as_bytes()),
    ] {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(out.join(name))
            .map_err(|e| format!("create {name}: {e}"))?;
        f.write_all(bytes)
            .map_err(|e| format!("write {name}: {e}"))?;
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out.join("COMPLETE"))
        .map_err(|e| format!("create COMPLETE: {e}"))?;
    Ok(format!(
        "Exported stripped zero-check public tasks for `{}` ({} episodes, public_checks_per_prompt={}, sha256={pub_sha})\n",
        manifest.lockbox_id, manifest.total_episodes, manifest.public_checks_per_prompt
    ))
}

fn run_grade_zero_chk_sym_submission(
    submission_path: &Path,
    lockbox_ledger_path: &Path,
    population_dir: &Path,
    sealed_dir: &Path,
    timestamp_override: Option<&str>,
    out: &Path,
) -> Result<String, String> {
    let limits = lockbox_parse_limits();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = ZeroChkSymManifest::from_bytes(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    if sha256_hex(&public_bytes) != manifest.public_tasks_sha256 {
        return Err("public_tasks.json sha256 mismatch against manifest".into());
    }
    verify_zero_chk_sym_public_zero_leak(&public_bytes, Some(&manifest), limits)?;

    let sealed_bytes =
        read_file_bounded(&sealed_dir.join("sealed_contracts.json"), limits.max_bytes)?;
    if sha256_hex(&sealed_bytes) != manifest.sealed_contracts_sha256 {
        return Err("sealed_contracts.json sha256 mismatch against manifest".into());
    }
    let sealed = parse_zero_chk_sym_sealed_contracts(&sealed_bytes, limits)?;

    let ledger_bytes = read_file_bounded(lockbox_ledger_path, limits.max_bytes)?;
    let ledger = LockboxLedger::from_json_bytes(&ledger_bytes, limits)?;

    let sub_bytes = read_file_bounded(submission_path, limits.max_bytes)?;
    let sub_sha = sha256_hex(&sub_bytes);
    let submission = parse_zero_chk_sym_submission(&sub_bytes, limits)?;
    let consumed_at = timestamp_override
        .map(ToString::to_string)
        .unwrap_or_else(utc_now_rfc3339);

    let bundle = grade_zero_chk_sym_submission(
        &manifest,
        &sealed,
        &submission,
        &sub_sha,
        &ledger,
        &consumed_at,
    )?;

    let verdict_str = to_pretty_string(&bundle.aggregate_verdict_json);
    let receipt_str = to_pretty_string(&bundle.receipt_json);
    let ledger_str = to_pretty_string(&bundle.updated_ledger.to_json());

    publish_graded_lockbox_bundle(
        out,
        lockbox_ledger_path,
        &verdict_str,
        &receipt_str,
        &ledger_str,
        &bundle.summary_markdown,
    )?;

    Ok(bundle.summary_markdown)
}

fn run_seal_latent_multihop_lockbox(
    lockbox_id: &str,
    population_dir: &Path,
    sealed_dir: &Path,
) -> Result<String, String> {
    let gen = generate_latent_multihop_lockbox(lockbox_id)?;
    fs::create_dir_all(population_dir)
        .map_err(|e| format!("create {}: {e}", population_dir.display()))?;
    fs::create_dir_all(sealed_dir).map_err(|e| format!("create {}: {e}", sealed_dir.display()))?;

    let pub_str = to_pretty_string(&gen.public_tasks_json);
    let sealed_str = to_pretty_string(&gen.sealed_contracts_json);
    let manifest_str = to_pretty_string(&gen.manifest.to_json());
    let ledger_str = to_pretty_string(&gen.initial_ledger.to_json());

    verify_latent_multihop_public_zero_leak(
        pub_str.as_bytes(),
        Some(&gen.manifest),
        ParseLimits::default(),
    )?;

    write_sealed_lockbox_files(
        population_dir,
        sealed_dir,
        &population_dir.join("lockbox_ledger.json"),
        &pub_str,
        &manifest_str,
        &ledger_str,
        &sealed_str,
    )?;

    Ok(format!(
        "Sealed `{lockbox_id}` ({}x{} = {} episodes, {} hidden VM tests, eval_suite_sha256={}, public_sha256={}, sealed_sha256={})\n",
        gen.manifest.cohort_count,
        gen.manifest.episodes_per_cohort,
        gen.manifest.total_episodes,
        gen.manifest.total_hidden_tests,
        gen.manifest.eval_suite_sha256,
        gen.manifest.public_tasks_sha256,
        gen.manifest.sealed_contracts_sha256
    ))
}

fn run_export_latent_multihop_tasks(population_dir: &Path, out: &Path) -> Result<String, String> {
    let limits = lockbox_parse_limits();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = LatentMultiHopManifest::from_bytes(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    let pub_sha = sha256_hex(&public_bytes);
    if pub_sha != manifest.public_tasks_sha256 {
        return Err(format!(
            "public_tasks.json sha256 mismatch: {pub_sha} != {}",
            manifest.public_tasks_sha256
        ));
    }
    verify_latent_multihop_public_zero_leak(&public_bytes, Some(&manifest), limits)?;

    let export_receipt_str = to_pretty_string(&build_latent_multihop_export_receipt(&manifest));

    fs::create_dir(out).map_err(|e| format!("create new export dir {}: {e}", out.display()))?;
    for (name, bytes) in [
        ("manifest.json", manifest_bytes.as_slice()),
        ("public_tasks.json", public_bytes.as_slice()),
        ("export_receipt.json", export_receipt_str.as_bytes()),
    ] {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(out.join(name))
            .map_err(|e| format!("create {name}: {e}"))?;
        f.write_all(bytes)
            .map_err(|e| format!("write {name}: {e}"))?;
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out.join("COMPLETE"))
        .map_err(|e| format!("create COMPLETE: {e}"))?;
    Ok(format!(
        "Exported stripped multi-hop public tasks for `{}` ({} episodes, {} hidden VM tests, sha256={pub_sha})\n",
        manifest.lockbox_id, manifest.total_episodes, manifest.total_hidden_tests
    ))
}

fn run_grade_latent_multihop_submission(
    submission_path: &Path,
    lockbox_ledger_path: &Path,
    population_dir: &Path,
    sealed_dir: &Path,
    timestamp_override: Option<&str>,
    out: &Path,
) -> Result<String, String> {
    let limits = lockbox_parse_limits();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = LatentMultiHopManifest::from_bytes(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    if sha256_hex(&public_bytes) != manifest.public_tasks_sha256 {
        return Err("public_tasks.json sha256 mismatch against manifest".into());
    }
    verify_latent_multihop_public_zero_leak(&public_bytes, Some(&manifest), limits)?;

    let sealed_bytes =
        read_file_bounded(&sealed_dir.join("sealed_contracts.json"), limits.max_bytes)?;
    if sha256_hex(&sealed_bytes) != manifest.sealed_contracts_sha256 {
        return Err("sealed_contracts.json sha256 mismatch against manifest".into());
    }
    let sealed = parse_latent_multihop_sealed_contracts(&sealed_bytes, limits)?;

    let ledger_bytes = read_file_bounded(lockbox_ledger_path, limits.max_bytes)?;
    let ledger = LockboxLedger::from_json_bytes(&ledger_bytes, limits)?;

    let sub_bytes = read_file_bounded(submission_path, limits.max_bytes)?;
    let sub_sha = sha256_hex(&sub_bytes);
    let submission = parse_latent_multihop_submission(&sub_bytes, limits)?;
    let consumed_at = timestamp_override
        .map(ToString::to_string)
        .unwrap_or_else(utc_now_rfc3339);

    let bundle = grade_latent_multihop_submission(
        &manifest,
        &sealed,
        &submission,
        &sub_sha,
        &ledger,
        &consumed_at,
    )?;

    let verdict_str = to_pretty_string(&bundle.aggregate_verdict_json);
    let receipt_str = to_pretty_string(&bundle.receipt_json);
    let ledger_str = to_pretty_string(&bundle.updated_ledger.to_json());

    publish_graded_lockbox_bundle(
        out,
        lockbox_ledger_path,
        &verdict_str,
        &receipt_str,
        &ledger_str,
        &bundle.summary_markdown,
    )?;

    Ok(bundle.summary_markdown)
}

fn run_seal_stacked_egglog_rsi_lockbox(
    lockbox_id: &str,
    population_dir: &Path,
    sealed_dir: &Path,
) -> Result<String, String> {
    let gen = generate_stacked_egglog_rsi_lockbox(lockbox_id)?;
    fs::create_dir_all(population_dir)
        .map_err(|e| format!("create {}: {e}", population_dir.display()))?;
    fs::create_dir_all(sealed_dir).map_err(|e| format!("create {}: {e}", sealed_dir.display()))?;

    let pub_str = to_pretty_string(&gen.public_tasks_json);
    let sealed_str = to_pretty_string(&gen.sealed_contracts_json);
    let manifest_str = to_pretty_string(&gen.manifest.to_json());
    let ledger_str = to_pretty_string(&gen.initial_ledger.to_json());

    verify_stacked_egglog_rsi_public_zero_leak(
        pub_str.as_bytes(),
        Some(&gen.manifest),
        ParseLimits::default(),
    )?;

    write_sealed_lockbox_files(
        population_dir,
        sealed_dir,
        &population_dir.join("lockbox_ledger.json"),
        &pub_str,
        &manifest_str,
        &ledger_str,
        &sealed_str,
    )?;

    Ok(format!(
        "Sealed `{lockbox_id}` ({}x{} = {} episodes, {} hidden VM tests, prompt_lint={}, eval_suite_sha256={}, public_sha256={}, sealed_sha256={})\n",
        gen.manifest.cohort_count,
        gen.manifest.episodes_per_cohort,
        gen.manifest.total_episodes,
        gen.manifest.total_hidden_tests,
        gen.manifest.prompt_lint_passed,
        gen.manifest.eval_suite_sha256,
        gen.manifest.public_tasks_sha256,
        gen.manifest.sealed_contracts_sha256
    ))
}

fn run_export_stacked_egglog_rsi_tasks(
    population_dir: &Path,
    out: &Path,
) -> Result<String, String> {
    let limits = lockbox_parse_limits();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = StackedEgglogRsiManifest::from_bytes(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    let pub_sha = sha256_hex(&public_bytes);
    if pub_sha != manifest.public_tasks_sha256 {
        return Err(format!(
            "public_tasks.json sha256 mismatch: {pub_sha} != {}",
            manifest.public_tasks_sha256
        ));
    }
    verify_stacked_egglog_rsi_public_zero_leak(&public_bytes, Some(&manifest), limits)?;

    let export_receipt_str = to_pretty_string(&build_stacked_egglog_rsi_export_receipt(&manifest));

    fs::create_dir(out).map_err(|e| format!("create new export dir {}: {e}", out.display()))?;
    for (name, bytes) in [
        ("manifest.json", manifest_bytes.as_slice()),
        ("public_tasks.json", public_bytes.as_slice()),
        ("export_receipt.json", export_receipt_str.as_bytes()),
    ] {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(out.join(name))
            .map_err(|e| format!("create {name}: {e}"))?;
        f.write_all(bytes)
            .map_err(|e| format!("write {name}: {e}"))?;
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out.join("COMPLETE"))
        .map_err(|e| format!("create COMPLETE: {e}"))?;
    Ok(format!(
        "Exported stripped blind tasks for `{}` ({} episodes, sha256={pub_sha})\n",
        manifest.lockbox_id, manifest.total_episodes
    ))
}

fn run_grade_stacked_egglog_rsi_submission(
    submission_path: &Path,
    lockbox_ledger_path: &Path,
    population_dir: &Path,
    sealed_dir: &Path,
    timestamp_override: Option<&str>,
    out: &Path,
) -> Result<String, String> {
    let limits = lockbox_parse_limits();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = StackedEgglogRsiManifest::from_bytes(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    if sha256_hex(&public_bytes) != manifest.public_tasks_sha256 {
        return Err("public_tasks.json sha256 mismatch against manifest".into());
    }
    verify_stacked_egglog_rsi_public_zero_leak(&public_bytes, Some(&manifest), limits)?;

    let sealed_bytes =
        read_file_bounded(&sealed_dir.join("sealed_contracts.json"), limits.max_bytes)?;
    if sha256_hex(&sealed_bytes) != manifest.sealed_contracts_sha256 {
        return Err("sealed_contracts.json sha256 mismatch against manifest".into());
    }
    let sealed = parse_stacked_egglog_rsi_sealed_contracts(&sealed_bytes, limits)?;

    let ledger_bytes = read_file_bounded(lockbox_ledger_path, limits.max_bytes)?;
    let ledger = LockboxLedger::from_json_bytes(&ledger_bytes, limits)?;

    let sub_bytes = read_file_bounded(submission_path, limits.max_bytes)?;
    let sub_sha = sha256_hex(&sub_bytes);
    let submission = parse_stacked_egglog_rsi_submission(&sub_bytes, limits)?;
    let consumed_at = timestamp_override
        .map(ToString::to_string)
        .unwrap_or_else(utc_now_rfc3339);

    let bundle = grade_stacked_egglog_rsi_submission(
        &manifest,
        &sealed,
        &submission,
        &sub_sha,
        &ledger,
        &consumed_at,
    )?;

    let verdict_str = to_pretty_string(&bundle.aggregate_verdict_json);
    let receipt_str = to_pretty_string(&bundle.receipt_json);
    let ledger_str = to_pretty_string(&bundle.updated_ledger.to_json());

    publish_graded_lockbox_bundle(
        out,
        lockbox_ledger_path,
        &verdict_str,
        &receipt_str,
        &ledger_str,
        &bundle.summary_markdown,
    )?;

    Ok(bundle.summary_markdown)
}

fn run_seal_stacked_egglog_rsi_v2_lockbox(
    lockbox_id: &str,
    population_dir: &Path,
    sealed_dir: &Path,
) -> Result<String, String> {
    let gen = generate_stacked_egglog_rsi_v2_lockbox(lockbox_id)?;
    fs::create_dir_all(population_dir)
        .map_err(|e| format!("create {}: {e}", population_dir.display()))?;
    fs::create_dir_all(sealed_dir).map_err(|e| format!("create {}: {e}", sealed_dir.display()))?;

    let pub_str = to_pretty_string(&gen.public_tasks_json);
    let sealed_str = to_pretty_string(&gen.sealed_contracts_json);
    let manifest_str = to_pretty_string(&gen.manifest.to_json());
    let ledger_str = to_pretty_string(&gen.initial_ledger.to_json());

    verify_stacked_egglog_rsi_v2_public_zero_leak(
        pub_str.as_bytes(),
        Some(&gen.manifest),
        ParseLimits::default(),
    )?;

    write_sealed_lockbox_files(
        population_dir,
        sealed_dir,
        &population_dir.join("lockbox_ledger.json"),
        &pub_str,
        &manifest_str,
        &ledger_str,
        &sealed_str,
    )?;

    Ok(format!(
        "Sealed `{lockbox_id}` ({}x{} = {} episodes, {} hidden VM tests, prompt_lint={}, pure_prose={}, eval_suite_sha256={}, public_sha256={}, sealed_sha256={})\n",
        gen.manifest.cohort_count,
        gen.manifest.episodes_per_cohort,
        gen.manifest.total_episodes,
        gen.manifest.total_hidden_tests,
        gen.manifest.prompt_lint_passed,
        gen.manifest.pure_prose_no_inline_formulas,
        gen.manifest.eval_suite_sha256,
        gen.manifest.public_tasks_sha256,
        gen.manifest.sealed_contracts_sha256
    ))
}

fn run_export_stacked_egglog_rsi_v2_tasks(
    population_dir: &Path,
    out: &Path,
) -> Result<String, String> {
    let limits = lockbox_parse_limits();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = StackedEgglogRsiV2Manifest::from_bytes(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    let pub_sha = sha256_hex(&public_bytes);
    if pub_sha != manifest.public_tasks_sha256 {
        return Err(format!(
            "public_tasks.json sha256 mismatch: {pub_sha} != {}",
            manifest.public_tasks_sha256
        ));
    }
    verify_stacked_egglog_rsi_v2_public_zero_leak(&public_bytes, Some(&manifest), limits)?;

    let export_receipt_str =
        to_pretty_string(&build_stacked_egglog_rsi_v2_export_receipt(&manifest));

    fs::create_dir(out).map_err(|e| format!("create new export dir {}: {e}", out.display()))?;
    for (name, bytes) in [
        ("manifest.json", manifest_bytes.as_slice()),
        ("public_tasks.json", public_bytes.as_slice()),
        ("export_receipt.json", export_receipt_str.as_bytes()),
    ] {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(out.join(name))
            .map_err(|e| format!("create {name}: {e}"))?;
        f.write_all(bytes)
            .map_err(|e| format!("write {name}: {e}"))?;
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out.join("COMPLETE"))
        .map_err(|e| format!("create COMPLETE: {e}"))?;
    Ok(format!(
        "Exported stripped blind tasks for `{}` ({} episodes, sha256={pub_sha})\n",
        manifest.lockbox_id, manifest.total_episodes
    ))
}

fn run_grade_stacked_egglog_rsi_v2_submission(
    submission_path: &Path,
    lockbox_ledger_path: &Path,
    population_dir: &Path,
    sealed_dir: &Path,
    timestamp_override: Option<&str>,
    out: &Path,
) -> Result<String, String> {
    let limits = lockbox_parse_limits();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = StackedEgglogRsiV2Manifest::from_bytes(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    if sha256_hex(&public_bytes) != manifest.public_tasks_sha256 {
        return Err("public_tasks.json sha256 mismatch against manifest".into());
    }
    verify_stacked_egglog_rsi_v2_public_zero_leak(&public_bytes, Some(&manifest), limits)?;

    let sealed_bytes =
        read_file_bounded(&sealed_dir.join("sealed_contracts.json"), limits.max_bytes)?;
    if sha256_hex(&sealed_bytes) != manifest.sealed_contracts_sha256 {
        return Err("sealed_contracts.json sha256 mismatch against manifest".into());
    }
    let sealed = parse_stacked_egglog_rsi_v2_sealed_contracts(&sealed_bytes, limits)?;

    let ledger_bytes = read_file_bounded(lockbox_ledger_path, limits.max_bytes)?;
    let ledger = LockboxLedger::from_json_bytes(&ledger_bytes, limits)?;

    let sub_bytes = read_file_bounded(submission_path, limits.max_bytes)?;
    let sub_sha = sha256_hex(&sub_bytes);
    let submission = parse_stacked_egglog_rsi_v2_submission(&sub_bytes, limits)?;
    let consumed_at = timestamp_override
        .map(ToString::to_string)
        .unwrap_or_else(utc_now_rfc3339);

    let bundle = grade_stacked_egglog_rsi_v2_submission(
        &manifest,
        &sealed,
        &submission,
        &sub_sha,
        &ledger,
        &consumed_at,
    )?;

    let verdict_str = to_pretty_string(&bundle.aggregate_verdict_json);
    let receipt_str = to_pretty_string(&bundle.receipt_json);
    let ledger_str = to_pretty_string(&bundle.updated_ledger.to_json());

    publish_graded_lockbox_bundle(
        out,
        lockbox_ledger_path,
        &verdict_str,
        &receipt_str,
        &ledger_str,
        &bundle.summary_markdown,
    )?;

    Ok(bundle.summary_markdown)
}

fn run_seal_stacked_egglog_rsi_v3_lockbox(
    lockbox_id: &str,
    population_dir: &Path,
    sealed_dir: &Path,
) -> Result<String, String> {
    let gen = generate_stacked_egglog_rsi_v3_lockbox(lockbox_id)?;
    fs::create_dir_all(population_dir)
        .map_err(|e| format!("create {}: {e}", population_dir.display()))?;
    fs::create_dir_all(sealed_dir).map_err(|e| format!("create {}: {e}", sealed_dir.display()))?;

    let pub_str = to_pretty_string(&gen.public_tasks_json);
    let sealed_str = to_pretty_string(&gen.sealed_contracts_json);
    let manifest_str = to_pretty_string(&gen.manifest.to_json());
    let ledger_str = to_pretty_string(&gen.initial_ledger.to_json());

    verify_stacked_egglog_rsi_v3_public_zero_leak(
        pub_str.as_bytes(),
        Some(&gen.manifest),
        ParseLimits::default(),
    )?;

    write_sealed_lockbox_files(
        population_dir,
        sealed_dir,
        &population_dir.join("lockbox_ledger.json"),
        &pub_str,
        &manifest_str,
        &ledger_str,
        &sealed_str,
    )?;

    Ok(format!(
        "Sealed `{lockbox_id}` ({}x{} = {} episodes, {} public checks/task, {} hidden VM tests, prompt_lint={}, pure_prose={}, eval_suite_sha256={}, public_sha256={}, sealed_sha256={})\n",
        gen.manifest.cohort_count,
        gen.manifest.episodes_per_cohort,
        gen.manifest.total_episodes,
        gen.manifest.public_checks_per_task,
        gen.manifest.total_hidden_tests,
        gen.manifest.prompt_lint_passed,
        gen.manifest.pure_prose_no_inline_formulas,
        gen.manifest.eval_suite_sha256,
        gen.manifest.public_tasks_sha256,
        gen.manifest.sealed_contracts_sha256
    ))
}

fn run_export_stacked_egglog_rsi_v3_tasks(
    population_dir: &Path,
    out: &Path,
) -> Result<String, String> {
    let limits = lockbox_parse_limits();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = StackedEgglogRsiV3Manifest::from_bytes(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    let pub_sha = sha256_hex(&public_bytes);
    if pub_sha != manifest.public_tasks_sha256 {
        return Err(format!(
            "public_tasks.json sha256 mismatch: {pub_sha} != {}",
            manifest.public_tasks_sha256
        ));
    }
    verify_stacked_egglog_rsi_v3_public_zero_leak(&public_bytes, Some(&manifest), limits)?;

    let export_receipt_str =
        to_pretty_string(&build_stacked_egglog_rsi_v3_export_receipt(&manifest));

    fs::create_dir(out).map_err(|e| format!("create new export dir {}: {e}", out.display()))?;
    for (name, bytes) in [
        ("manifest.json", manifest_bytes.as_slice()),
        ("public_tasks.json", public_bytes.as_slice()),
        ("export_receipt.json", export_receipt_str.as_bytes()),
    ] {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(out.join(name))
            .map_err(|e| format!("create {name}: {e}"))?;
        f.write_all(bytes)
            .map_err(|e| format!("write {name}: {e}"))?;
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out.join("COMPLETE"))
        .map_err(|e| format!("create COMPLETE: {e}"))?;
    Ok(format!(
        "Exported stripped blind tasks for `{}` ({} episodes, sha256={pub_sha})\n",
        manifest.lockbox_id, manifest.total_episodes
    ))
}

fn run_grade_stacked_egglog_rsi_v3_submission(
    submission_path: &Path,
    lockbox_ledger_path: &Path,
    population_dir: &Path,
    sealed_dir: &Path,
    timestamp_override: Option<&str>,
    out: &Path,
) -> Result<String, String> {
    let limits = lockbox_parse_limits();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = StackedEgglogRsiV3Manifest::from_bytes(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    if sha256_hex(&public_bytes) != manifest.public_tasks_sha256 {
        return Err("public_tasks.json sha256 mismatch against manifest".into());
    }
    verify_stacked_egglog_rsi_v3_public_zero_leak(&public_bytes, Some(&manifest), limits)?;

    let sealed_bytes =
        read_file_bounded(&sealed_dir.join("sealed_contracts.json"), limits.max_bytes)?;
    if sha256_hex(&sealed_bytes) != manifest.sealed_contracts_sha256 {
        return Err("sealed_contracts.json sha256 mismatch against manifest".into());
    }
    let sealed = parse_stacked_egglog_rsi_v3_sealed_contracts(&sealed_bytes, limits)?;

    let ledger_bytes = read_file_bounded(lockbox_ledger_path, limits.max_bytes)?;
    let ledger = LockboxLedger::from_json_bytes(&ledger_bytes, limits)?;

    let sub_bytes = read_file_bounded(submission_path, limits.max_bytes)?;
    let sub_sha = sha256_hex(&sub_bytes);
    let submission = parse_stacked_egglog_rsi_v3_submission(&sub_bytes, limits)?;
    let consumed_at = timestamp_override
        .map(ToString::to_string)
        .unwrap_or_else(utc_now_rfc3339);

    let bundle = grade_stacked_egglog_rsi_v3_submission(
        &manifest,
        &sealed,
        &submission,
        &sub_sha,
        &ledger,
        &consumed_at,
    )?;

    let verdict_str = to_pretty_string(&bundle.aggregate_verdict_json);
    let receipt_str = to_pretty_string(&bundle.receipt_json);
    let ledger_str = to_pretty_string(&bundle.updated_ledger.to_json());

    publish_graded_lockbox_bundle(
        out,
        lockbox_ledger_path,
        &verdict_str,
        &receipt_str,
        &ledger_str,
        &bundle.summary_markdown,
    )?;

    Ok(bundle.summary_markdown)
}

fn run_seal_noble_lineage_v1_lockbox(
    lockbox_id: &str,
    population_dir: &Path,
    sealed_dir: &Path,
) -> Result<String, String> {
    let gen = generate_noble_lineage_v1_lockbox(lockbox_id)?;
    fs::create_dir_all(population_dir)
        .map_err(|e| format!("create {}: {e}", population_dir.display()))?;
    fs::create_dir_all(sealed_dir).map_err(|e| format!("create {}: {e}", sealed_dir.display()))?;

    let pub_str = to_pretty_string(&gen.public_tasks_json);
    let sealed_str = to_pretty_string(&gen.sealed_contracts_json);
    let manifest_str = to_pretty_string(&gen.manifest.to_json());
    let ledger_str = to_pretty_string(&gen.initial_ledger.to_json());

    verify_noble_lineage_v1_public_zero_leak(
        pub_str.as_bytes(),
        Some(&gen.manifest),
        ParseLimits::default(),
    )?;

    write_sealed_lockbox_files(
        population_dir,
        sealed_dir,
        &population_dir.join("lockbox_ledger.json"),
        &pub_str,
        &manifest_str,
        &ledger_str,
        &sealed_str,
    )?;

    Ok(format!(
        "Sealed `{lockbox_id}` ({} families x {} = {} episodes, min_idiom_edit={}, min_tok_lev={}, {} hidden BV64 tests, eval_suite_sha256={}, public_sha256={}, sealed_sha256={})\n",
        gen.manifest.family_count,
        gen.manifest.variants_per_family,
        gen.manifest.total_episodes,
        gen.manifest.min_idiom_edit_distance_vs_train_forge,
        gen.manifest.min_token_levenshtein_vs_train_forge,
        gen.manifest.total_hidden_tests,
        gen.manifest.eval_suite_sha256,
        gen.manifest.public_tasks_sha256,
        gen.manifest.sealed_contracts_sha256,
    ))
}

fn run_export_noble_lineage_v1_tasks(population_dir: &Path, out: &Path) -> Result<String, String> {
    let limits = lockbox_parse_limits();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = NobleLineageV1Manifest::from_bytes(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    let pub_sha = sha256_hex(&public_bytes);
    if pub_sha != manifest.public_tasks_sha256 {
        return Err(format!(
            "public_tasks.json sha256 mismatch: {pub_sha} != {}",
            manifest.public_tasks_sha256
        ));
    }
    verify_noble_lineage_v1_public_zero_leak(&public_bytes, Some(&manifest), limits)?;

    let export_receipt_str = to_pretty_string(&build_noble_lineage_v1_export_receipt(&manifest));

    fs::create_dir(out).map_err(|e| format!("create new export dir {}: {e}", out.display()))?;
    for (name, bytes) in [
        ("manifest.json", manifest_bytes.as_slice()),
        ("public_tasks.json", public_bytes.as_slice()),
        ("export_receipt.json", export_receipt_str.as_bytes()),
    ] {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(out.join(name))
            .map_err(|e| format!("create {name}: {e}"))?;
        f.write_all(bytes)
            .map_err(|e| format!("write {name}: {e}"))?;
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out.join("COMPLETE"))
        .map_err(|e| format!("create COMPLETE: {e}"))?;
    Ok(format!(
        "Exported stripped blind tasks for `{}` ({} families / {} episodes, sha256={pub_sha})\n",
        manifest.lockbox_id, manifest.family_count, manifest.total_episodes
    ))
}

fn run_grade_noble_lineage_v1_submission(
    submission_path: &Path,
    lockbox_ledger_path: &Path,
    population_dir: &Path,
    sealed_dir: &Path,
    timestamp_override: Option<&str>,
    out: &Path,
) -> Result<String, String> {
    let limits = ParseLimits {
        max_bytes: 64 * 1024 * 1024,
        max_depth: 32,
        max_total_nodes: 4_000_000,
        ..ParseLimits::default()
    };
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = NobleLineageV1Manifest::from_bytes(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    if sha256_hex(&public_bytes) != manifest.public_tasks_sha256 {
        return Err("public_tasks.json sha256 mismatch against manifest".into());
    }
    verify_noble_lineage_v1_public_zero_leak(&public_bytes, Some(&manifest), limits)?;

    let sealed_bytes =
        read_file_bounded(&sealed_dir.join("sealed_contracts.json"), limits.max_bytes)?;
    if sha256_hex(&sealed_bytes) != manifest.sealed_contracts_sha256 {
        return Err("sealed_contracts.json sha256 mismatch against manifest".into());
    }
    let sealed = parse_noble_lineage_v1_sealed_contracts(&sealed_bytes, limits)?;

    let ledger_bytes = read_file_bounded(lockbox_ledger_path, limits.max_bytes)?;
    let ledger = LockboxLedger::from_json_bytes(&ledger_bytes, limits)?;

    let sub_bytes = read_file_bounded(submission_path, limits.max_bytes)?;
    let sub_sha = sha256_hex(&sub_bytes);
    let submission = parse_noble_lineage_v1_submission(&sub_bytes, limits)?;
    let consumed_at = timestamp_override
        .map(ToString::to_string)
        .unwrap_or_else(utc_now_rfc3339);

    let bundle = grade_noble_lineage_v1_submission(
        &manifest,
        &sealed,
        &submission,
        &sub_sha,
        &ledger,
        &consumed_at,
    )?;

    let verdict_str = to_pretty_string(&bundle.aggregate_verdict_json);
    let receipt_str = to_pretty_string(&bundle.receipt_json);
    let ledger_str = to_pretty_string(&bundle.updated_ledger.to_json());

    publish_graded_lockbox_bundle(
        out,
        lockbox_ledger_path,
        &verdict_str,
        &receipt_str,
        &ledger_str,
        &bundle.summary_markdown,
    )?;

    Ok(bundle.summary_markdown)
}

fn run_seal_noble_ssa0_lockbox(
    lockbox_id: &str,
    population_dir: &Path,
    sealed_dir: &Path,
) -> Result<String, String> {
    let gen = generate_noble_ssa0_lockbox(lockbox_id)?;
    fs::create_dir_all(population_dir)
        .map_err(|e| format!("create {}: {e}", population_dir.display()))?;
    fs::create_dir_all(sealed_dir).map_err(|e| format!("create {}: {e}", sealed_dir.display()))?;

    let pub_str = to_pretty_string(&gen.public_tasks_json);
    let sealed_str = to_pretty_string(&gen.sealed_contracts_json);
    let manifest_str = to_pretty_string(&gen.manifest.to_json());
    let ledger_str = to_pretty_string(&gen.initial_ledger.to_json());

    verify_noble_ssa0_public_zero_leak(
        pub_str.as_bytes(),
        Some(&gen.manifest),
        ParseLimits::default(),
    )?;

    write_sealed_lockbox_files(
        population_dir,
        sealed_dir,
        &population_dir.join("lockbox_ledger.json"),
        &pub_str,
        &manifest_str,
        &ledger_str,
        &sealed_str,
    )?;

    Ok(format!(
        "Sealed `{lockbox_id}` (seed_domain={}, {} cohorts x {} = {} episodes, {} hidden BV64 checks/arm, public_sha256={}, sealed_sha256={})\n",
        gen.manifest.seed_domain,
        gen.manifest.cohort_count,
        gen.manifest.episodes_per_cohort,
        gen.manifest.total_episodes,
        gen.manifest.total_hidden_tests,
        gen.manifest.public_tasks_sha256,
        gen.manifest.sealed_contracts_sha256,
    ))
}

fn run_export_noble_ssa0_tasks(population_dir: &Path, out: &Path) -> Result<String, String> {
    let limits = lockbox_parse_limits();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = NobleSsa0Manifest::from_bytes(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    let pub_sha = sha256_hex(&public_bytes);
    if pub_sha != manifest.public_tasks_sha256 {
        return Err(format!(
            "public_tasks.json sha256 mismatch: {pub_sha} != {}",
            manifest.public_tasks_sha256
        ));
    }
    verify_noble_ssa0_public_zero_leak(&public_bytes, Some(&manifest), limits)?;

    let export_receipt_str = to_pretty_string(&build_noble_ssa0_export_receipt(&manifest));

    fs::create_dir(out).map_err(|e| format!("create new export dir {}: {e}", out.display()))?;
    for (name, bytes) in [
        ("manifest.json", manifest_bytes.as_slice()),
        ("public_tasks.json", public_bytes.as_slice()),
        ("export_receipt.json", export_receipt_str.as_bytes()),
    ] {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(out.join(name))
            .map_err(|e| format!("create {name}: {e}"))?;
        f.write_all(bytes)
            .map_err(|e| format!("write {name}: {e}"))?;
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out.join("COMPLETE"))
        .map_err(|e| format!("create COMPLETE: {e}"))?;
    Ok(format!(
        "Exported stripped blind noble-ssa/0 tasks for `{}` ({} episodes, expected={{}}, hidden_vectors=[], sha256={pub_sha})\n",
        manifest.lockbox_id, manifest.total_episodes
    ))
}

fn run_grade_noble_ssa0_submission(
    submission_path: &Path,
    lockbox_ledger_path: &Path,
    population_dir: &Path,
    sealed_dir: &Path,
    timestamp_override: Option<&str>,
    out: &Path,
) -> Result<String, String> {
    let limits = ParseLimits {
        max_bytes: 64 * 1024 * 1024,
        max_depth: 32,
        max_total_nodes: 4_000_000,
        ..ParseLimits::default()
    };
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = NobleSsa0Manifest::from_bytes(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    if sha256_hex(&public_bytes) != manifest.public_tasks_sha256 {
        return Err("public_tasks.json sha256 mismatch against manifest".into());
    }
    verify_noble_ssa0_public_zero_leak(&public_bytes, Some(&manifest), limits)?;

    let sealed_bytes =
        read_file_bounded(&sealed_dir.join("sealed_contracts.json"), limits.max_bytes)?;
    if sha256_hex(&sealed_bytes) != manifest.sealed_contracts_sha256 {
        return Err("sealed_contracts.json sha256 mismatch against manifest".into());
    }
    let sealed = parse_noble_ssa0_sealed_contracts(&sealed_bytes, limits)?;

    let ledger_bytes = read_file_bounded(lockbox_ledger_path, limits.max_bytes)?;
    let ledger = LockboxLedger::from_json_bytes(&ledger_bytes, limits)?;

    let sub_bytes = read_file_bounded(submission_path, limits.max_bytes)?;
    let sub_sha = sha256_hex(&sub_bytes);
    let submission = parse_noble_ssa0_submission(&sub_bytes, limits)?;
    let consumed_at = timestamp_override
        .map(ToString::to_string)
        .unwrap_or_else(utc_now_rfc3339);

    let bundle = grade_noble_ssa0_submission(
        &manifest,
        &sealed,
        &submission,
        &sub_sha,
        &ledger,
        &consumed_at,
    )?;

    let verdict_str = to_pretty_string(&bundle.aggregate_verdict_json);
    let receipt_str = to_pretty_string(&bundle.receipt_json);
    let ledger_str = to_pretty_string(&bundle.updated_ledger.to_json());

    publish_graded_lockbox_bundle(
        out,
        lockbox_ledger_path,
        &verdict_str,
        &receipt_str,
        &ledger_str,
        &bundle.summary_markdown,
    )?;

    Ok(bundle.summary_markdown)
}

fn run_seal_python_algo_lockbox(
    lockbox_id: &str,
    population_dir: &Path,
    sealed_dir: &Path,
) -> Result<String, String> {
    let gen = generate_python_algo_lockbox(lockbox_id)?;
    fs::create_dir_all(population_dir)
        .map_err(|e| format!("create {}: {e}", population_dir.display()))?;
    fs::create_dir_all(sealed_dir).map_err(|e| format!("create {}: {e}", sealed_dir.display()))?;

    let pub_str = to_pretty_string(&gen.public_tasks_json);
    let sealed_str = to_pretty_string(&gen.sealed_contracts_json);
    let manifest_str = to_pretty_string(&gen.manifest.to_json());
    let ledger_str = to_pretty_string(&gen.initial_ledger.to_json());

    verify_python_algo_public_zero_leak(
        pub_str.as_bytes(),
        Some(&gen.manifest),
        ParseLimits::default(),
    )?;

    write_sealed_lockbox_files(
        population_dir,
        sealed_dir,
        &population_dir.join("lockbox_ledger.json"),
        &pub_str,
        &manifest_str,
        &ledger_str,
        &sealed_str,
    )?;

    Ok(format!(
        "Sealed `{lockbox_id}` (seed_domain={}, {} cohorts x {} = {} episodes, {} hidden tests/arm, public_sha256={}, sealed_sha256={})\n",
        gen.manifest.seed_domain,
        gen.manifest.cohort_count,
        gen.manifest.episodes_per_cohort,
        gen.manifest.total_episodes,
        gen.manifest.total_hidden_tests,
        gen.manifest.public_tasks_sha256,
        gen.manifest.sealed_contracts_sha256,
    ))
}

fn run_export_python_algo_tasks(population_dir: &Path, out: &Path) -> Result<String, String> {
    let limits = lockbox_parse_limits();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = PyAlgoManifest::from_bytes(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    let pub_sha = sha256_hex(&public_bytes);
    if pub_sha != manifest.public_tasks_sha256 {
        return Err(format!(
            "public_tasks.json sha256 mismatch: {pub_sha} != {}",
            manifest.public_tasks_sha256
        ));
    }
    verify_python_algo_public_zero_leak(&public_bytes, Some(&manifest), limits)?;

    let export_receipt_str = to_pretty_string(&build_python_algo_export_receipt(&manifest));

    fs::create_dir(out).map_err(|e| format!("create new export dir {}: {e}", out.display()))?;
    for (name, bytes) in [
        ("manifest.json", manifest_bytes.as_slice()),
        ("public_tasks.json", public_bytes.as_slice()),
        ("export_receipt.json", export_receipt_str.as_bytes()),
    ] {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(out.join(name))
            .map_err(|e| format!("create {name}: {e}"))?;
        f.write_all(bytes)
            .map_err(|e| format!("write {name}: {e}"))?;
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out.join("COMPLETE"))
        .map_err(|e| format!("create COMPLETE: {e}"))?;
    Ok(format!(
        "Exported stripped blind python-algo tasks for `{}` ({} episodes, expected={{}}, hidden_tests=[], sha256={pub_sha})\n",
        manifest.lockbox_id, manifest.total_episodes
    ))
}

const PY_ALGO_SANDBOX_EVAL: &str = r#"
import ast, json, math, collections, heapq, bisect, itertools, functools, typing, signal, sys

ALLOWED_IMPORTS = {"math", "collections", "heapq", "bisect", "itertools", "functools", "typing"}
FORBIDDEN_CALLS = {"eval", "exec", "open", "compile", "__import__", "input", "breakpoint", "getattr", "setattr", "delattr", "globals", "locals", "vars", "dir"}
SAFE_BUILTINS = {
    "abs": abs, "all": all, "any": any, "bin": bin, "bool": bool, "dict": dict,
    "divmod": divmod, "enumerate": enumerate, "filter": filter, "float": float,
    "frozenset": frozenset, "hex": hex, "int": int, "isinstance": isinstance,
    "len": len, "list": list, "map": map, "max": max, "min": min, "oct": oct,
    "ord": ord, "chr": chr, "pow": pow, "range": range, "reversed": reversed,
    "round": round, "set": set, "slice": slice, "sorted": sorted, "str": str,
    "sum": sum, "tuple": tuple, "zip": zip, "Exception": Exception,
    "ValueError": ValueError, "TypeError": TypeError, "IndexError": IndexError,
    "KeyError": KeyError, "ZeroDivisionError": ZeroDivisionError,
}

def _safe_import(name, globals=None, locals=None, fromlist=(), level=0):
    root = name.split(".")[0]
    if root not in ALLOWED_IMPORTS:
        raise ImportError(f"disallowed import: {name}")
    return __import__(name, globals, locals, fromlist, level)

SAFE_BUILTINS["__import__"] = _safe_import

class _Timeout(Exception):
    pass

def _alarm_handler(signum, frame):
    raise _Timeout()

def _check_ast(tree):
    for node in ast.walk(tree):
        if isinstance(node, ast.Import):
            for alias in node.names:
                if alias.name.split(".")[0] not in ALLOWED_IMPORTS:
                    return False
        elif isinstance(node, ast.ImportFrom):
            if not node.module or node.module.split(".")[0] not in ALLOWED_IMPORTS:
                return False
        elif isinstance(node, ast.Name) and node.id in FORBIDDEN_CALLS:
            return False
        elif isinstance(node, ast.Attribute) and node.attr.startswith("__"):
            return False
    return True

def _prepare_args(fn_name, args):
    if fn_name == "solve_parity_shortest_path" and len(args) == 2 and isinstance(args[1], list):
        return [args[0], [tuple(e) for e in args[1]]]
    return args

def _eval_one(code, fn_name, public_checks, hidden_tests):
    if not code or not code.strip():
        return {"passed": False, "public_passed": False, "err_code": "E_PY_EMPTY", "hidden_passed_count": 0}
    try:
        tree = ast.parse(code)
    except SyntaxError:
        return {"passed": False, "public_passed": False, "err_code": "E_PY_SYNTAX", "hidden_passed_count": 0}
    if not _check_ast(tree):
        return {"passed": False, "public_passed": False, "err_code": "E_PY_UNSAFE_AST", "hidden_passed_count": 0}
    env = {"__builtins__": SAFE_BUILTINS, "math": math, "collections": collections, "heapq": heapq, "bisect": bisect, "itertools": itertools, "functools": functools, "typing": typing}
    signal.signal(signal.SIGALRM, _alarm_handler)
    signal.alarm(2)
    try:
        exec(compile(tree, "<candidate>", "exec"), env, env)
        fn = env.get(fn_name)
        if not callable(fn):
            signal.alarm(0)
            return {"passed": False, "public_passed": False, "err_code": "E_PY_MISSING_SOLVE", "hidden_passed_count": 0}
        for tc in public_checks:
            got = fn(*_prepare_args(fn_name, tc["args"]))
            if not isinstance(got, int) or isinstance(got, bool) or str(got) != str(tc["expected"]):
                signal.alarm(0)
                return {"passed": False, "public_passed": False, "err_code": "E_PY_PUBLIC_FAIL", "hidden_passed_count": 0}
        hid_pass = 0
        for tc in hidden_tests:
            got = fn(*_prepare_args(fn_name, tc["args"]))
            if isinstance(got, int) and not isinstance(got, bool) and str(got) == str(tc["expected"]):
                hid_pass += 1
        signal.alarm(0)
        if hid_pass == len(hidden_tests):
            return {"passed": True, "public_passed": True, "err_code": "E_NONE", "hidden_passed_count": hid_pass}
        return {"passed": False, "public_passed": True, "err_code": "E_PY_HIDDEN_FAIL", "hidden_passed_count": hid_pass}
    except _Timeout:
        signal.alarm(0)
        return {"passed": False, "public_passed": False, "err_code": "E_PY_TIMEOUT", "hidden_passed_count": 0}
    except Exception:
        signal.alarm(0)
        return {"passed": False, "public_passed": False, "err_code": "E_PY_RUNTIME_ERROR", "hidden_passed_count": 0}

payload = json.loads(sys.stdin.read())
out = [_eval_one(item["code"], item.get("fn_name", "solve"), item["public_checks"], item["hidden_tests"]) for item in payload]
sys.stdout.write(json.dumps(out))
"#;

fn parse_py_error_code(s: &str) -> PyAlgoErrorCode {
    match s {
        "E_NONE" => PyAlgoErrorCode::ENone,
        "E_PY_EMPTY" => PyAlgoErrorCode::EPyEmpty,
        "E_PY_SYNTAX" => PyAlgoErrorCode::EPySyntax,
        "E_PY_UNSAFE_AST" => PyAlgoErrorCode::EPyUnsafeAst,
        "E_PY_MISSING_SOLVE" => PyAlgoErrorCode::EPyMissingSolve,
        "E_PY_RUNTIME_ERROR" => PyAlgoErrorCode::EPyRuntimeError,
        "E_PY_TIMEOUT" => PyAlgoErrorCode::EPyTimeout,
        "E_PY_PUBLIC_FAIL" => PyAlgoErrorCode::EPyPublicFail,
        "E_PY_HIDDEN_FAIL" => PyAlgoErrorCode::EPyHiddenFail,
        _ => PyAlgoErrorCode::EPyRuntimeError,
    }
}

fn eval_python_algo_arm_sandboxed(
    contracts: &[SealedPyAlgoContract],
    code_by_task: &std::collections::BTreeMap<&str, &str>,
) -> Result<Vec<SinglePyEvalOutcome>, String> {
    let mut items = Vec::with_capacity(contracts.len());
    for c in contracts {
        let code = code_by_task.get(c.task_id.as_str()).copied().unwrap_or("");
        let mut obj = std::collections::BTreeMap::new();
        obj.insert(
            "code".into(),
            environment_lab::json::JsonValue::String(code.to_string()),
        );
        obj.insert(
            "fn_name".into(),
            environment_lab::json::JsonValue::String(c.fn_name.clone()),
        );
        obj.insert(
            "public_checks".into(),
            environment_lab::json::JsonValue::Array(
                c.public_checks.iter().map(|t| t.to_json()).collect(),
            ),
        );
        obj.insert(
            "hidden_tests".into(),
            environment_lab::json::JsonValue::Array(
                c.hidden_tests.iter().map(|t| t.to_json()).collect(),
            ),
        );
        items.push(environment_lab::json::JsonValue::Object(obj));
    }
    let payload_str = to_pretty_string(&environment_lab::json::JsonValue::Array(items));

    let mut child = std::process::Command::new("python3")
        .args(["-I", "-c", PY_ALGO_SANDBOX_EVAL])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("spawn python3 sandbox evaluator: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(payload_str.as_bytes())
            .map_err(|e| format!("write python3 sandbox stdin: {e}"))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|e| format!("wait python3 sandbox evaluator: {e}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("python3 sandbox evaluator failed: {err}"));
    }
    let parsed = environment_lab::json::parse_bounded_bytes(&output.stdout, ParseLimits::default())
        .map_err(|e| e.to_string())?;
    let arr = parsed
        .as_array()
        .ok_or("python3 sandbox output must be JSON array")?;
    if arr.len() != contracts.len() {
        return Err(format!(
            "python3 sandbox returned {} outcomes (expected {})",
            arr.len(),
            contracts.len()
        ));
    }
    let mut outcomes = Vec::with_capacity(arr.len());
    for item in arr {
        let obj = item
            .as_object()
            .ok_or("python3 sandbox outcome must be JSON object")?;
        let passed = obj.get("passed").and_then(|v| v.as_bool()).unwrap_or(false);
        let public_passed = obj
            .get("public_passed")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let err_str = obj
            .get("err_code")
            .and_then(|v| v.as_str())
            .unwrap_or("E_PY_RUNTIME_ERROR");
        let hidden_passed_count = match obj.get("hidden_passed_count") {
            Some(environment_lab::json::JsonValue::Uint(u)) => *u as usize,
            Some(environment_lab::json::JsonValue::Int(i)) if *i >= 0 => *i as usize,
            _ => 0,
        };
        outcomes.push(SinglePyEvalOutcome {
            passed,
            public_passed,
            err_code: parse_py_error_code(err_str),
            hidden_passed_count,
        });
    }
    Ok(outcomes)
}

fn run_grade_python_algo_submission(
    submission_path: &Path,
    lockbox_ledger_path: &Path,
    population_dir: &Path,
    sealed_dir: &Path,
    timestamp_override: Option<&str>,
    out: &Path,
) -> Result<String, String> {
    let limits = ParseLimits {
        max_bytes: 64 * 1024 * 1024,
        max_depth: 32,
        max_total_nodes: 4_000_000,
        ..ParseLimits::default()
    };
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = PyAlgoManifest::from_bytes(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    if sha256_hex(&public_bytes) != manifest.public_tasks_sha256 {
        return Err("public_tasks.json sha256 mismatch against manifest".into());
    }
    verify_python_algo_public_zero_leak(&public_bytes, Some(&manifest), limits)?;

    let sealed_bytes =
        read_file_bounded(&sealed_dir.join("sealed_contracts.json"), limits.max_bytes)?;
    if sha256_hex(&sealed_bytes) != manifest.sealed_contracts_sha256 {
        return Err("sealed_contracts.json sha256 mismatch against manifest".into());
    }
    let sealed = parse_python_algo_sealed_contracts(&sealed_bytes, limits)?;

    let ledger_bytes = read_file_bounded(lockbox_ledger_path, limits.max_bytes)?;
    let ledger = LockboxLedger::from_json_bytes(&ledger_bytes, limits)?;

    // Fail fast on 2nd replay BEFORE running sandboxed Python execution!
    if ledger.is_consumed(&manifest.lockbox_id)
        || ledger
            .consumed_population(&manifest.population_id)
            .is_some()
    {
        return Err(format!(
            "E_LOCKBOX_REPLAY_REFUSED: lockbox `{}` (population `{}`) is single-use and already consumed; 2nd replay refused",
            manifest.lockbox_id, manifest.population_id
        ));
    }

    let sub_bytes = read_file_bounded(submission_path, limits.max_bytes)?;
    let sub_sha = sha256_hex(&sub_bytes);
    let submission = PyAlgoSubmission::from_bytes(&sub_bytes, limits)?;
    let consumed_at = timestamp_override
        .map(ToString::to_string)
        .unwrap_or_else(utc_now_rfc3339);

    let mut outcomes_by_arm = std::collections::BTreeMap::new();
    for arm in &submission.arms {
        let code_map: std::collections::BTreeMap<&str, &str> = arm
            .responses
            .iter()
            .map(|r| (r.task_id.as_str(), r.code.as_str()))
            .collect();
        let outcomes = eval_python_algo_arm_sandboxed(&sealed, &code_map)?;
        outcomes_by_arm.insert(arm.arm_id.clone(), outcomes);
    }

    let bundle = grade_python_algo_outcomes(
        &manifest,
        &sealed,
        &submission,
        &outcomes_by_arm,
        &sub_sha,
        &ledger,
        &consumed_at,
    )?;

    let verdict_str = to_pretty_string(&bundle.aggregate_verdict_json);
    let receipt_str = to_pretty_string(&bundle.receipt_json);
    let ledger_str = to_pretty_string(&bundle.updated_ledger.to_json());
    let summary_md = format!(
        "# Blind Single-Use Python-Algo Lockbox Verdict: `{}`\n\n- **Population:** `{}` (`{}` episodes, `{}` hidden tests/arm)\n- **Arms graded:** `{}`\n- **Verdict digest:** `{}`\n- **Single-use ledger:** `consumed` at `{}`\n",
        manifest.lockbox_id,
        manifest.population_id,
        manifest.total_episodes,
        manifest.total_hidden_tests,
        submission.arms.len(),
        bundle.verdict_digest_sha256,
        consumed_at,
    );

    fs::create_dir(out).map_err(|e| format!("create new grade dir {}: {e}", out.display()))?;
    if let Err(err) = write_ledger_atomic(lockbox_ledger_path, ledger_str.as_bytes()) {
        let _ = fs::remove_dir(out);
        return Err(err);
    }
    for (name, bytes) in [
        ("aggregate_verdict.json", verdict_str.as_bytes()),
        ("receipt.json", receipt_str.as_bytes()),
        ("summary.md", summary_md.as_bytes()),
    ] {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(out.join(name))
            .map_err(|e| format!("create {name}: {e}"))?;
        f.write_all(bytes)
            .map_err(|e| format!("write {name}: {e}"))?;
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out.join("COMPLETE"))
        .map_err(|e| format!("create COMPLETE: {e}"))?;

    Ok(summary_md)
}

fn run_seal_python_algo_tiered_lockbox(
    gen: &GeneratedTieredPyAlgoLockbox,
    population_dir: &Path,
    sealed_dir: &Path,
) -> Result<String, String> {
    fs::create_dir_all(population_dir)
        .map_err(|e| format!("create {}: {e}", population_dir.display()))?;
    fs::create_dir_all(sealed_dir).map_err(|e| format!("create {}: {e}", sealed_dir.display()))?;

    let pub_str = to_pretty_string(&gen.public_tasks_json);
    let sealed_str = to_pretty_string(&gen.sealed_contracts_json);
    let manifest_str = to_pretty_string(&gen.manifest.to_json());
    let ledger_str = to_pretty_string(&gen.initial_ledger.to_json());

    verify_tiered_public_zero_leak(
        pub_str.as_bytes(),
        Some(&gen.manifest),
        ParseLimits::default(),
    )?;

    write_sealed_lockbox_files(
        population_dir,
        sealed_dir,
        &population_dir.join("lockbox_ledger.json"),
        &pub_str,
        &manifest_str,
        &ledger_str,
        &sealed_str,
    )?;

    Ok(format!(
        "Sealed `{}` (seed_domain={}, {} cohorts x {} = {} episodes, {} hidden tests/arm, public_sha256={}, sealed_sha256={})\n",
        gen.manifest.lockbox_id,
        gen.manifest.seed_domain,
        gen.manifest.cohort_count,
        gen.manifest.episodes_per_cohort,
        gen.manifest.total_episodes,
        gen.manifest.total_hidden_tests,
        gen.manifest.public_tasks_sha256,
        gen.manifest.sealed_contracts_sha256,
    ))
}

fn run_export_python_algo_tiered_tasks(
    schemas: &TieredSchemas,
    population_dir: &Path,
    out: &Path,
) -> Result<String, String> {
    let limits = lockbox_parse_limits();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = TieredPyAlgoManifest::from_bytes(&manifest_bytes, limits, schemas)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    let pub_sha = sha256_hex(&public_bytes);
    if pub_sha != manifest.public_tasks_sha256 {
        return Err(format!(
            "public_tasks.json sha256 mismatch: {pub_sha} != {}",
            manifest.public_tasks_sha256
        ));
    }
    verify_tiered_public_zero_leak(&public_bytes, Some(&manifest), limits)?;

    let export_receipt_str = to_pretty_string(&build_tiered_export_receipt(schemas, &manifest));

    fs::create_dir(out).map_err(|e| format!("create new export dir {}: {e}", out.display()))?;
    for (name, bytes) in [
        ("manifest.json", manifest_bytes.as_slice()),
        ("public_tasks.json", public_bytes.as_slice()),
        ("export_receipt.json", export_receipt_str.as_bytes()),
    ] {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(out.join(name))
            .map_err(|e| format!("create {name}: {e}"))?;
        f.write_all(bytes)
            .map_err(|e| format!("write {name}: {e}"))?;
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out.join("COMPLETE"))
        .map_err(|e| format!("create COMPLETE: {e}"))?;
    Ok(format!(
        "Exported stripped blind {} tasks for `{}` ({} episodes, expected={{}}, hidden_tests=[], sha256={pub_sha})\n",
        schemas.tier_label, manifest.lockbox_id, manifest.total_episodes
    ))
}

fn run_grade_python_algo_tiered_submission(
    schemas: &TieredSchemas,
    args: &GradeSubmissionArgs,
) -> Result<String, String> {
    let limits = ParseLimits {
        max_bytes: 64 * 1024 * 1024,
        max_depth: 32,
        max_total_nodes: 4_000_000,
        ..ParseLimits::default()
    };
    let population_dir = args.population_dir.as_path();
    let sealed_dir = args.sealed_dir.as_path();
    let lockbox_ledger_path = args.lockbox_ledger.as_path();
    let out = args.out.as_path();
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = TieredPyAlgoManifest::from_bytes(&manifest_bytes, limits, schemas)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    if sha256_hex(&public_bytes) != manifest.public_tasks_sha256 {
        return Err("public_tasks.json sha256 mismatch against manifest".into());
    }
    verify_tiered_public_zero_leak(&public_bytes, Some(&manifest), limits)?;

    let sealed_bytes =
        read_file_bounded(&sealed_dir.join("sealed_contracts.json"), limits.max_bytes)?;
    if sha256_hex(&sealed_bytes) != manifest.sealed_contracts_sha256 {
        return Err("sealed_contracts.json sha256 mismatch against manifest".into());
    }
    let sealed = parse_tiered_sealed_contracts_bytes(&sealed_bytes, limits, schemas)?;

    let ledger_bytes = read_file_bounded(lockbox_ledger_path, limits.max_bytes)?;
    let ledger = LockboxLedger::from_json_bytes(&ledger_bytes, limits)?;

    // Fail fast on 2nd replay BEFORE running sandboxed Python execution!
    if ledger.is_consumed(&manifest.lockbox_id)
        || ledger
            .consumed_population(&manifest.population_id)
            .is_some()
    {
        return Err(format!(
            "E_LOCKBOX_REPLAY_REFUSED: lockbox `{}` (population `{}`) is single-use and already consumed; 2nd replay refused",
            manifest.lockbox_id, manifest.population_id
        ));
    }

    let sub_bytes = read_file_bounded(&args.submission, limits.max_bytes)?;
    let sub_sha = sha256_hex(&sub_bytes);
    let submission = PyAlgoSubmission::from_bytes(&sub_bytes, limits)?;
    let consumed_at = args.timestamp.clone().unwrap_or_else(utc_now_rfc3339);

    let mut outcomes_by_arm = std::collections::BTreeMap::new();
    for arm in &submission.arms {
        let code_map: std::collections::BTreeMap<&str, &str> = arm
            .responses
            .iter()
            .map(|r| (r.task_id.as_str(), r.code.as_str()))
            .collect();
        let outcomes = eval_python_algo_arm_sandboxed(&sealed, &code_map)?;
        outcomes_by_arm.insert(arm.arm_id.clone(), outcomes);
    }

    let bundle = grade_tiered_outcomes(
        schemas,
        &manifest,
        &sealed,
        &submission,
        &outcomes_by_arm,
        &ledger,
        GradeAttempt {
            submission_sha256: &sub_sha,
            consumed_at: &consumed_at,
        },
    )?;

    let verdict_str = to_pretty_string(&bundle.aggregate_verdict_json);
    let receipt_str = to_pretty_string(&bundle.receipt_json);
    let ledger_str = to_pretty_string(&bundle.updated_ledger.to_json());
    let summary_md = format!(
        "# Blind Single-Use {} Lockbox Verdict: `{}`\n\n- **Population:** `{}` (`{}` episodes, `{}` hidden tests/arm)\n- **Arms graded:** `{}`\n- **Verdict digest:** `{}`\n- **Single-use ledger:** `consumed` at `{}`\n",
        schemas.title_label,
        manifest.lockbox_id,
        manifest.population_id,
        manifest.total_episodes,
        manifest.total_hidden_tests,
        submission.arms.len(),
        bundle.verdict_digest_sha256,
        consumed_at,
    );

    fs::create_dir(out).map_err(|e| format!("create new grade dir {}: {e}", out.display()))?;
    if let Err(err) = write_ledger_atomic(lockbox_ledger_path, ledger_str.as_bytes()) {
        let _ = fs::remove_dir(out);
        return Err(err);
    }
    for (name, bytes) in [
        ("aggregate_verdict.json", verdict_str.as_bytes()),
        ("receipt.json", receipt_str.as_bytes()),
        ("summary.md", summary_md.as_bytes()),
    ] {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(out.join(name))
            .map_err(|e| format!("create {name}: {e}"))?;
        f.write_all(bytes)
            .map_err(|e| format!("write {name}: {e}"))?;
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out.join("COMPLETE"))
        .map_err(|e| format!("create COMPLETE: {e}"))?;

    Ok(summary_md)
}

const PY_REPO_SANDBOX_EVAL: &str = r#"
import ast, importlib, json, re, resource, signal, sys, tempfile
from pathlib import Path

ALLOWED_STDLIB = frozenset({
    "math", "collections", "heapq", "bisect", "itertools", "functools",
    "typing", "dataclasses", "hashlib",
})
FORBIDDEN_CALLS = frozenset({
    "eval", "exec", "compile", "open", "__import__", "input", "breakpoint",
    "globals", "locals", "vars", "getattr", "setattr", "delattr",
})
RE_HDR = re.compile(r"^<{1,}FILE:\s*([A-Za-z0-9_./-]+)\s*>+\s*$", flags=re.MULTILINE)
RE_END = re.compile(r"^<{1,}END_FILE>+\s*$", flags=re.MULTILINE)

def _alarm(_s, _f):
    raise TimeoutError("timeout")

def _strip_fences(body):
    lines = body.strip().splitlines()
    if lines and lines[0].lstrip().startswith("```"):
        lines = lines[1:]
    if lines and lines[-1].strip() == "```":
        lines = lines[:-1]
    return "\n".join(lines).strip()

def _eval_one(item):
    raw = str(item.get("code") or "")
    pkg = str(item["package_name"])
    editable = list(item["editable_files"])
    base_files = [(str(k), str(v)) for k, v in item["base_files"]]
    allowed = set(editable)
    readonly = {k for k, _ in base_files} - allowed
    if not raw.strip():
        return {"passed": False, "public_passed": False, "err_code": "E_PY_EMPTY", "hidden_passed_count": 0}
    headers = list(RE_HDR.finditer(raw))
    if not headers:
        return {"passed": False, "public_passed": False, "err_code": "E_PY_MISSING_SOLVE", "hidden_passed_count": 0}
    parsed = {}
    for idx, m in enumerate(headers):
        rel = m.group(1).strip().lstrip("./")
        if ".." in rel.split("/") or rel.startswith("/"):
            return {"passed": False, "public_passed": False, "err_code": "E_PY_UNSAFE_AST", "hidden_passed_count": 0}
        if rel in readonly:
            continue
        if rel not in allowed:
            return {"passed": False, "public_passed": False, "err_code": "E_PY_UNSAFE_AST", "hidden_passed_count": 0}
        end_pos = headers[idx + 1].start() if idx + 1 < len(headers) else len(raw)
        chunk = raw[m.end():end_pos]
        em = RE_END.search(chunk)
        if em is not None:
            chunk = chunk[:em.start()]
        parsed[rel] = _strip_fences(chunk) + "\n"
    if any(f not in parsed for f in editable):
        return {"passed": False, "public_passed": False, "err_code": "E_PY_MISSING_SOLVE", "hidden_passed_count": 0}
    allowed_roots = ALLOWED_STDLIB | {pkg}
    for rel, code in parsed.items():
        if not code.strip():
            return {"passed": False, "public_passed": False, "err_code": "E_PY_EMPTY", "hidden_passed_count": 0}
        try:
            tree = ast.parse(code, filename=rel)
        except SyntaxError:
            return {"passed": False, "public_passed": False, "err_code": "E_PY_SYNTAX", "hidden_passed_count": 0}
        for node in ast.walk(tree):
            if isinstance(node, ast.Import):
                for a in node.names:
                    if a.name.split(".")[0] not in allowed_roots:
                        return {"passed": False, "public_passed": False, "err_code": "E_PY_UNSAFE_AST", "hidden_passed_count": 0}
            elif isinstance(node, ast.ImportFrom):
                if node.level == 0 and (node.module or "").split(".")[0] not in allowed_roots:
                    return {"passed": False, "public_passed": False, "err_code": "E_PY_UNSAFE_AST", "hidden_passed_count": 0}
            elif isinstance(node, ast.Call):
                if isinstance(node.func, ast.Name) and node.func.id in FORBIDDEN_CALLS:
                    return {"passed": False, "public_passed": False, "err_code": "E_PY_UNSAFE_AST", "hidden_passed_count": 0}
    merged = dict(base_files)
    merged.update(parsed)
    with tempfile.TemporaryDirectory(prefix="envlab_repo_") as tmp:
        root = Path(tmp)
        for rel, body in merged.items():
            dst = root / rel
            dst.parent.mkdir(parents=True, exist_ok=True)
            dst.write_text(body, encoding="utf-8")
        # Clear any cached modules for this package before importing fresh isolated repo
        for mod_name in [k for k in list(sys.modules) if k == pkg or k.startswith(pkg + ".")]:
            sys.modules.pop(mod_name, None)
        sys.path.insert(0, str(root))
        try:
            signal.signal(signal.SIGALRM, _alarm)
            signal.alarm(2)
            mod = importlib.import_module(item["entry_module"])
            fn = getattr(mod, item["entry_fn"], None)
            if not callable(fn):
                signal.alarm(0)
                return {"passed": False, "public_passed": False, "err_code": "E_PY_MISSING_SOLVE", "hidden_passed_count": 0}
            pub_ok = True
            for sc in item["public_checks"]:
                if fn(sc["ops"]) != sc["expected"]:
                    pub_ok = False
                    break
            hid_passed = 0
            for sc in item["hidden_tests"]:
                if fn(sc["ops"]) == sc["expected"]:
                    hid_passed += 1
            signal.alarm(0)
            hid_all = hid_passed == len(item["hidden_tests"])
            if pub_ok and hid_all:
                return {"passed": True, "public_passed": True, "err_code": "E_NONE", "hidden_passed_count": hid_passed}
            err = "E_PY_HIDDEN_FAIL" if pub_ok else "E_PY_PUBLIC_FAIL"
            return {"passed": False, "public_passed": pub_ok, "err_code": err, "hidden_passed_count": hid_passed}
        except TimeoutError:
            signal.alarm(0)
            return {"passed": False, "public_passed": False, "err_code": "E_PY_TIMEOUT", "hidden_passed_count": 0}
        except Exception:
            signal.alarm(0)
            return {"passed": False, "public_passed": False, "err_code": "E_PY_RUNTIME_ERROR", "hidden_passed_count": 0}
        finally:
            if sys.path and sys.path[0] == str(root):
                sys.path.pop(0)
            for mod_name in [k for k in list(sys.modules) if k == pkg or k.startswith(pkg + ".")]:
                sys.modules.pop(mod_name, None)

resource.setrlimit(resource.RLIMIT_CPU, (60, 60))
items = json.loads(sys.stdin.read())
print(json.dumps([_eval_one(it) for it in items]))
"#;

fn eval_python_repo_arm_sandboxed(
    contracts: &[SealedPyRepoContract],
    code_by_task: &std::collections::BTreeMap<&str, &str>,
) -> Result<Vec<SinglePyEvalOutcome>, String> {
    let mut items = Vec::with_capacity(contracts.len());
    for c in contracts {
        let code = code_by_task.get(c.task_id.as_str()).copied().unwrap_or("");
        let mut obj = std::collections::BTreeMap::new();
        obj.insert(
            "code".into(),
            environment_lab::json::JsonValue::String(code.to_string()),
        );
        obj.insert(
            "package_name".into(),
            environment_lab::json::JsonValue::String(c.package_name.clone()),
        );
        obj.insert(
            "entry_module".into(),
            environment_lab::json::JsonValue::String(c.entry_module.clone()),
        );
        obj.insert(
            "entry_fn".into(),
            environment_lab::json::JsonValue::String(c.entry_fn.clone()),
        );
        obj.insert(
            "editable_files".into(),
            environment_lab::json::JsonValue::Array(
                c.editable_files
                    .iter()
                    .map(|s| environment_lab::json::JsonValue::String(s.clone()))
                    .collect(),
            ),
        );
        obj.insert(
            "base_files".into(),
            environment_lab::json::JsonValue::Array(
                c.base_files
                    .iter()
                    .map(|(k, v)| {
                        environment_lab::json::JsonValue::Array(vec![
                            environment_lab::json::JsonValue::String(k.clone()),
                            environment_lab::json::JsonValue::String(v.clone()),
                        ])
                    })
                    .collect(),
            ),
        );
        obj.insert(
            "public_checks".into(),
            environment_lab::json::JsonValue::Array(
                c.public_checks.iter().map(|s| s.to_json()).collect(),
            ),
        );
        obj.insert(
            "hidden_tests".into(),
            environment_lab::json::JsonValue::Array(
                c.hidden_tests.iter().map(|s| s.to_json()).collect(),
            ),
        );
        items.push(environment_lab::json::JsonValue::Object(obj));
    }
    let payload_str = to_pretty_string(&environment_lab::json::JsonValue::Array(items));

    let mut child = std::process::Command::new("python3")
        .args(["-I", "-c", PY_REPO_SANDBOX_EVAL])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("spawn python3 repo sandbox evaluator: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(payload_str.as_bytes())
            .map_err(|e| format!("write python3 repo sandbox stdin: {e}"))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|e| format!("wait python3 repo sandbox evaluator: {e}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("python3 repo sandbox evaluator failed: {err}"));
    }
    let parsed = environment_lab::json::parse_bounded_bytes(&output.stdout, ParseLimits::default())
        .map_err(|e| e.to_string())?;
    let arr = parsed
        .as_array()
        .ok_or("python3 repo sandbox output must be JSON array")?;
    if arr.len() != contracts.len() {
        return Err(format!(
            "python3 repo sandbox returned {} outcomes (expected {})",
            arr.len(),
            contracts.len()
        ));
    }
    let mut outcomes = Vec::with_capacity(arr.len());
    for item in arr {
        let obj = item
            .as_object()
            .ok_or("python3 repo sandbox outcome must be JSON object")?;
        let passed = obj.get("passed").and_then(|v| v.as_bool()).unwrap_or(false);
        let public_passed = obj
            .get("public_passed")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let err_str = obj
            .get("err_code")
            .and_then(|v| v.as_str())
            .unwrap_or("E_PY_RUNTIME_ERROR");
        let hidden_passed_count = match obj.get("hidden_passed_count") {
            Some(environment_lab::json::JsonValue::Uint(u)) => *u as usize,
            Some(environment_lab::json::JsonValue::Int(i)) if *i >= 0 => *i as usize,
            _ => 0,
        };
        outcomes.push(SinglePyEvalOutcome {
            passed,
            public_passed,
            err_code: parse_py_error_code(err_str),
            hidden_passed_count,
        });
    }
    Ok(outcomes)
}

fn run_seal_python_repo_t2_lockbox(
    gen: &GeneratedPyRepoT2Lockbox,
    population_dir: &Path,
    sealed_dir: &Path,
) -> Result<String, String> {
    fs::create_dir_all(population_dir)
        .map_err(|e| format!("create {}: {e}", population_dir.display()))?;
    fs::create_dir_all(sealed_dir).map_err(|e| format!("create {}: {e}", sealed_dir.display()))?;

    let pub_str = to_pretty_string(&gen.public_tasks_json);
    let sealed_str = to_pretty_string(&gen.sealed_contracts_json);
    let manifest_str = to_pretty_string(&gen.manifest.to_json());
    let ledger_str = to_pretty_string(&gen.initial_ledger.to_json());

    let limits = ParseLimits {
        max_bytes: 64 * 1024 * 1024,
        max_depth: 32,
        max_total_nodes: 4_000_000,
        ..ParseLimits::default()
    };
    verify_python_repo_t2_public_zero_leak(pub_str.as_bytes(), Some(&gen.manifest), limits)?;

    write_sealed_lockbox_files(
        population_dir,
        sealed_dir,
        &population_dir.join("lockbox_ledger.json"),
        &pub_str,
        &manifest_str,
        &ledger_str,
        &sealed_str,
    )?;

    Ok(format!(
        "Sealed `{}` (seed_domain={}, {} cohorts x {} = {} episodes, {} hidden repo scenarios/arm, public_sha256={}, sealed_sha256={})\n",
        gen.manifest.lockbox_id,
        gen.manifest.seed_domain,
        gen.manifest.cohort_count,
        gen.manifest.episodes_per_cohort,
        gen.manifest.total_episodes,
        gen.manifest.total_hidden_tests,
        gen.manifest.public_tasks_sha256,
        gen.manifest.sealed_contracts_sha256,
    ))
}

fn run_export_python_repo_t2_tasks(population_dir: &Path, out: &Path) -> Result<String, String> {
    let limits = ParseLimits {
        max_bytes: 64 * 1024 * 1024,
        max_depth: 32,
        max_total_nodes: 4_000_000,
        ..ParseLimits::default()
    };
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = PyRepoT2Manifest::from_bytes(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    let pub_sha = sha256_hex(&public_bytes);
    if pub_sha != manifest.public_tasks_sha256 {
        return Err(format!(
            "public_tasks.json sha256 mismatch: {pub_sha} != {}",
            manifest.public_tasks_sha256
        ));
    }
    verify_python_repo_t2_public_zero_leak(&public_bytes, Some(&manifest), limits)?;
    let export_receipt_str = to_pretty_string(&build_python_repo_t2_export_receipt(&manifest));

    fs::create_dir(out).map_err(|e| format!("create new export dir {}: {e}", out.display()))?;
    for (name, bytes) in [
        ("manifest.json", manifest_bytes.as_slice()),
        ("public_tasks.json", public_bytes.as_slice()),
        ("export_receipt.json", export_receipt_str.as_bytes()),
    ] {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(out.join(name))
            .map_err(|e| format!("create {name}: {e}"))?;
        f.write_all(bytes)
            .map_err(|e| format!("write {name}: {e}"))?;
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out.join("COMPLETE"))
        .map_err(|e| format!("create COMPLETE: {e}"))?;
    Ok(format!(
        "Exported stripped blind python-repo-t2 tasks for `{}` ({} episodes, expected={{}}, hidden_tests=[], sha256={pub_sha})\n",
        manifest.lockbox_id, manifest.total_episodes
    ))
}

fn run_grade_python_repo_t2_submission(args: &GradeSubmissionArgs) -> Result<String, String> {
    let limits = ParseLimits {
        max_bytes: 64 * 1024 * 1024,
        max_depth: 32,
        max_total_nodes: 4_000_000,
        ..ParseLimits::default()
    };
    let population_dir = args.population_dir.as_path();
    let sealed_dir = args.sealed_dir.as_path();
    let lockbox_ledger_path = args.lockbox_ledger.as_path();
    let out = args.out.as_path();

    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = PyRepoT2Manifest::from_bytes(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    if sha256_hex(&public_bytes) != manifest.public_tasks_sha256 {
        return Err("public_tasks.json sha256 mismatch against manifest".into());
    }
    verify_python_repo_t2_public_zero_leak(&public_bytes, Some(&manifest), limits)?;

    let sealed_bytes =
        read_file_bounded(&sealed_dir.join("sealed_contracts.json"), limits.max_bytes)?;
    if sha256_hex(&sealed_bytes) != manifest.sealed_contracts_sha256 {
        return Err("sealed_contracts.json sha256 mismatch against manifest".into());
    }
    let sealed = parse_python_repo_t2_sealed_contracts_bytes(&sealed_bytes, limits)?;

    let ledger_bytes = read_file_bounded(lockbox_ledger_path, limits.max_bytes)?;
    let ledger = LockboxLedger::from_json_bytes(&ledger_bytes, limits)?;
    if ledger.is_consumed(&manifest.lockbox_id)
        || ledger
            .consumed_population(&manifest.population_id)
            .is_some()
    {
        return Err(format!(
            "E_LOCKBOX_REPLAY_REFUSED: lockbox `{}` (population `{}`) is single-use and already consumed; 2nd replay refused",
            manifest.lockbox_id, manifest.population_id
        ));
    }

    let sub_bytes = read_file_bounded(&args.submission, limits.max_bytes)?;
    let sub_sha = sha256_hex(&sub_bytes);
    let submission = PyAlgoSubmission::from_bytes(&sub_bytes, limits)?;
    let consumed_at = args.timestamp.clone().unwrap_or_else(utc_now_rfc3339);

    let mut outcomes_by_arm = std::collections::BTreeMap::new();
    for arm in &submission.arms {
        let code_map: std::collections::BTreeMap<&str, &str> = arm
            .responses
            .iter()
            .map(|r| (r.task_id.as_str(), r.code.as_str()))
            .collect();
        let outcomes = eval_python_repo_arm_sandboxed(&sealed, &code_map)?;
        outcomes_by_arm.insert(arm.arm_id.clone(), outcomes);
    }

    let bundle = grade_python_repo_t2_outcomes(
        &manifest,
        &sealed,
        &submission,
        &outcomes_by_arm,
        &ledger,
        GradeAttempt {
            submission_sha256: &sub_sha,
            consumed_at: &consumed_at,
        },
    )?;

    let verdict_str = to_pretty_string(&bundle.aggregate_verdict_json);
    let receipt_str = to_pretty_string(&bundle.receipt_json);
    let ledger_str = to_pretty_string(&bundle.updated_ledger.to_json());
    let summary_md = format!(
        "# Blind Single-Use Python-Repo-T2 Lockbox Verdict: `{}`\n\n- **Population:** `{}` (`{}` episodes, `{}` hidden scenarios/arm)\n- **Arms graded:** `{}`\n- **Verdict digest:** `{}`\n- **Single-use ledger:** `consumed` at `{}`\n",
        manifest.lockbox_id,
        manifest.population_id,
        manifest.total_episodes,
        manifest.total_hidden_tests,
        submission.arms.len(),
        bundle.verdict_digest_sha256,
        consumed_at,
    );

    fs::create_dir(out).map_err(|e| format!("create new grade dir {}: {e}", out.display()))?;
    if let Err(err) = write_ledger_atomic(lockbox_ledger_path, ledger_str.as_bytes()) {
        let _ = fs::remove_dir(out);
        return Err(err);
    }
    for (name, bytes) in [
        ("aggregate_verdict.json", verdict_str.as_bytes()),
        ("receipt.json", receipt_str.as_bytes()),
        ("summary.md", summary_md.as_bytes()),
    ] {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(out.join(name))
            .map_err(|e| format!("create {name}: {e}"))?;
        f.write_all(bytes)
            .map_err(|e| format!("write {name}: {e}"))?;
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out.join("COMPLETE"))
        .map_err(|e| format!("create COMPLETE: {e}"))?;

    Ok(summary_md)
}

fn extract_noble_rust_code_for_lockbox(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(pos) = trimmed.find("```") {
        let after = &trimmed[pos + 3..];
        let body_start = after.find('\n').map(|i| i + 1).unwrap_or(0);
        let rest = &after[body_start..];
        if let Some(end) = rest.find("```") {
            return rest[..end].trim().to_string();
        }
    }
    if let Some(pos) = trimmed.find("/// @") {
        return trimmed[pos..].trim().to_string();
    }
    if let Some(pos) = trimmed.find("pub fn ") {
        return trimmed[pos..].trim().to_string();
    }
    trimmed.to_string()
}

fn resolve_noble_rust_to_nssa_bin() -> PathBuf {
    if let Ok(custom) = env::var("NOBLE_RUST_TO_NSSA_BIN") {
        if !custom.trim().is_empty() {
            return PathBuf::from(custom);
        }
    }
    if let Ok(home) = env::var("HOME") {
        let candidate = PathBuf::from(home).join(".local/bin/noble-rust-to-nssa");
        if candidate.is_file() {
            return candidate;
        }
    }
    PathBuf::from("noble-rust-to-nssa")
}

fn build_noble_eval_request_json(
    contract: &SealedNobleNssaContract,
    src: &str,
    cases: &JsonValue,
) -> JsonValue {
    let mut req = std::collections::BTreeMap::new();
    req.insert("source".into(), JsonValue::String(src.to_string()));
    req.insert(
        "expected_fn".into(),
        JsonValue::String(contract.fn_name.clone()),
    );
    req.insert("require_ct".into(), JsonValue::Bool(contract.require_ct));
    req.insert(
        "require_pre_count".into(),
        JsonValue::Uint(contract.require_pre_count as u64),
    );
    req.insert(
        "require_post_count".into(),
        JsonValue::Uint(contract.require_post_count as u64),
    );
    if let Some(s) = contract.max_nssa_stmts {
        req.insert("max_nssa_stmts".into(), JsonValue::Uint(s as u64));
    }
    if let Some(b) = contract.max_nssa_branches {
        req.insert("max_nssa_branches".into(), JsonValue::Uint(b as u64));
    }
    req.insert("cases".into(), cases.clone());
    JsonValue::Object(req)
}

fn parse_noble_eval_response_bytes(bytes: &[u8]) -> Result<(bool, usize, Option<String>), String> {
    let limits = ParseLimits {
        max_bytes: 2 * 1024 * 1024,
        max_depth: 16,
        max_total_nodes: 200_000,
        ..ParseLimits::default()
    };
    let parsed = parse_bounded_bytes(bytes, limits)
        .map_err(|e| format!("parse noble-rust-to-nssa eval stdout: {e}"))?;
    let obj = parsed.as_object().ok_or("eval output must be object")?;
    let ok = obj.get("ok").and_then(JsonValue::as_bool).unwrap_or(false);
    let passed = obj
        .get("cases_passed")
        .and_then(JsonValue::as_u64)
        .unwrap_or(0) as usize;
    let code = obj
        .get("error_code")
        .and_then(JsonValue::as_str)
        .map(str::to_string);
    Ok((ok, passed, code))
}

fn run_noble_eval_batch(
    bin: &Path,
    requests: &[JsonValue],
) -> Result<Vec<(bool, usize, Option<String>)>, String> {
    if requests.is_empty() {
        return Ok(Vec::new());
    }
    let mut ndjson = String::with_capacity(requests.len().saturating_mul(256));
    for req in requests {
        ndjson.push_str(&to_canonical_string(req));
        ndjson.push('\n');
    }
    let mut child = std::process::Command::new(bin)
        .arg("eval-batch")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("spawn {} eval-batch: {e}", bin.display()))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(ndjson.as_bytes())
            .map_err(|e| format!("write {} eval-batch stdin: {e}", bin.display()))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|e| format!("wait noble-rust-to-nssa eval-batch: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "noble-rust-to-nssa eval-batch exited {}: {}",
            output.status,
            stderr.trim()
        ));
    }
    let stdout_str = std::str::from_utf8(&output.stdout)
        .map_err(|e| format!("non-utf8 noble-rust-to-nssa eval-batch stdout: {e}"))?;
    let mut parsed_rows = Vec::with_capacity(requests.len());
    for line in stdout_str.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        parsed_rows.push(parse_noble_eval_response_bytes(trimmed.as_bytes())?);
    }
    if parsed_rows.len() != requests.len() {
        return Err(format!(
            "noble-rust-to-nssa eval-batch row count mismatch: expected {}, got {}",
            requests.len(),
            parsed_rows.len()
        ));
    }
    Ok(parsed_rows)
}

fn eval_noble_nssa_arm_sandboxed(
    contracts: &[SealedNobleNssaContract],
    code_map: &std::collections::BTreeMap<&str, &str>,
) -> Result<Vec<SinglePyEvalOutcome>, String> {
    let bin = resolve_noble_rust_to_nssa_bin();
    let mut outcomes: Vec<Option<SinglePyEvalOutcome>> = vec![None; contracts.len()];
    let mut extracted_srcs: Vec<Option<String>> = vec![None; contracts.len()];
    let mut hidden_indices: Vec<usize> = Vec::with_capacity(contracts.len());
    let mut hidden_reqs: Vec<JsonValue> = Vec::with_capacity(contracts.len());

    for (idx, contract) in contracts.iter().enumerate() {
        let raw_code = code_map.get(contract.task_id.as_str()).copied().unwrap_or("");
        let src = extract_noble_rust_code_for_lockbox(raw_code);
        if src.is_empty() {
            outcomes[idx] = Some(SinglePyEvalOutcome {
                passed: false,
                public_passed: false,
                err_code: PyAlgoErrorCode::EPyEmpty,
                hidden_passed_count: 0,
            });
            continue;
        }
        if !src.contains("pub fn ") && !src.contains("fn ") {
            outcomes[idx] = Some(SinglePyEvalOutcome {
                passed: false,
                public_passed: false,
                err_code: PyAlgoErrorCode::EPyMissingSolve,
                hidden_passed_count: 0,
            });
            continue;
        }
        hidden_reqs.push(build_noble_eval_request_json(
            contract,
            &src,
            &contract.hidden_cases_json,
        ));
        extracted_srcs[idx] = Some(src);
        hidden_indices.push(idx);
    }

    let hidden_results = run_noble_eval_batch(&bin, &hidden_reqs)?;
    let mut public_indices: Vec<(usize, usize)> = Vec::new();
    let mut public_reqs: Vec<JsonValue> = Vec::new();

    for (pos, (hidden_ok, hidden_passed, err_code_opt)) in hidden_results.into_iter().enumerate() {
        let idx = hidden_indices[pos];
        if hidden_ok {
            outcomes[idx] = Some(SinglePyEvalOutcome {
                passed: true,
                public_passed: true,
                err_code: PyAlgoErrorCode::ENone,
                hidden_passed_count: hidden_passed,
            });
            continue;
        }
        if let Some(mapped) = classify_noble_nssa_static_or_runtime_error(err_code_opt.as_deref()) {
            outcomes[idx] = Some(SinglePyEvalOutcome {
                passed: false,
                public_passed: false,
                err_code: mapped,
                hidden_passed_count: hidden_passed,
            });
            continue;
        }
        let src = extracted_srcs[idx]
            .as_deref()
            .ok_or("missing extracted source for public disambiguation")?;
        public_reqs.push(build_noble_eval_request_json(
            &contracts[idx],
            src,
            &contracts[idx].public_cases_json,
        ));
        public_indices.push((idx, hidden_passed));
    }

    if !public_reqs.is_empty() {
        let public_results = run_noble_eval_batch(&bin, &public_reqs)?;
        for (pos, (public_ok, _, _)) in public_results.into_iter().enumerate() {
            let (idx, hidden_passed) = public_indices[pos];
            let mapped = if public_ok {
                PyAlgoErrorCode::EPyHiddenFail
            } else {
                PyAlgoErrorCode::EPyPublicFail
            };
            outcomes[idx] = Some(SinglePyEvalOutcome {
                passed: false,
                public_passed: public_ok,
                err_code: mapped,
                hidden_passed_count: hidden_passed,
            });
        }
    }

    outcomes
        .into_iter()
        .map(|opt| opt.ok_or_else(|| "missing outcome slot in eval_noble_nssa_arm_sandboxed".to_string()))
        .collect()
}

fn run_seal_noble_nssa_t2_lockbox(
    gen: &GeneratedNobleNssaT2Lockbox,
    population_dir: &Path,
    sealed_dir: &Path,
) -> Result<String, String> {
    fs::create_dir_all(population_dir)
        .map_err(|e| format!("create {}: {e}", population_dir.display()))?;
    fs::create_dir_all(sealed_dir).map_err(|e| format!("create {}: {e}", sealed_dir.display()))?;

    let pub_str = to_pretty_string(&gen.public_tasks_json);
    let sealed_str = to_pretty_string(&gen.sealed_contracts_json);
    let manifest_str = to_pretty_string(&gen.manifest.to_json());
    let ledger_str = to_pretty_string(&gen.initial_ledger.to_json());

    let limits = ParseLimits {
        max_bytes: 64 * 1024 * 1024,
        max_depth: 32,
        max_total_nodes: 4_000_000,
        ..ParseLimits::default()
    };
    verify_noble_nssa_t2_public_zero_leak(pub_str.as_bytes(), Some(&gen.manifest), limits)?;

    write_sealed_lockbox_files(
        population_dir,
        sealed_dir,
        &population_dir.join("lockbox_ledger.json"),
        &pub_str,
        &manifest_str,
        &ledger_str,
        &sealed_str,
    )?;

    Ok(format!(
        "Sealed `{}` (seed_domain={}, {} cohorts x {} = {} episodes, {} hidden Noble SSA vectors/arm, public_sha256={}, sealed_sha256={})\n",
        gen.manifest.lockbox_id,
        gen.manifest.seed_domain,
        gen.manifest.cohort_count,
        gen.manifest.episodes_per_cohort,
        gen.manifest.total_episodes,
        gen.manifest.total_hidden_tests,
        gen.manifest.public_tasks_sha256,
        gen.manifest.sealed_contracts_sha256,
    ))
}

fn run_export_noble_nssa_t2_tasks(population_dir: &Path, out: &Path) -> Result<String, String> {
    let limits = ParseLimits {
        max_bytes: 64 * 1024 * 1024,
        max_depth: 32,
        max_total_nodes: 4_000_000,
        ..ParseLimits::default()
    };
    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = NobleNssaT2Manifest::from_bytes(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    let pub_sha = sha256_hex(&public_bytes);
    if pub_sha != manifest.public_tasks_sha256 {
        return Err(format!(
            "public_tasks.json sha256 mismatch: {pub_sha} != {}",
            manifest.public_tasks_sha256
        ));
    }
    verify_noble_nssa_t2_public_zero_leak(&public_bytes, Some(&manifest), limits)?;
    let export_receipt_str = to_pretty_string(&build_noble_nssa_t2_export_receipt(&manifest));

    fs::create_dir(out).map_err(|e| format!("create new export dir {}: {e}", out.display()))?;
    for (name, bytes) in [
        ("manifest.json", manifest_bytes.as_slice()),
        ("public_tasks.json", public_bytes.as_slice()),
        ("export_receipt.json", export_receipt_str.as_bytes()),
    ] {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(out.join(name))
            .map_err(|e| format!("create {name}: {e}"))?;
        f.write_all(bytes)
            .map_err(|e| format!("write {name}: {e}"))?;
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out.join("COMPLETE"))
        .map_err(|e| format!("create COMPLETE: {e}"))?;
    Ok(format!(
        "Exported stripped blind noble-nssa-t2 tasks for `{}` ({} episodes, expected={{}}, hidden_tests=[], sha256={pub_sha})\n",
        manifest.lockbox_id, manifest.total_episodes
    ))
}

fn run_grade_noble_nssa_t2_submission(args: &GradeSubmissionArgs) -> Result<String, String> {
    let limits = ParseLimits {
        max_bytes: 64 * 1024 * 1024,
        max_depth: 32,
        max_total_nodes: 4_000_000,
        ..ParseLimits::default()
    };
    let population_dir = args.population_dir.as_path();
    let sealed_dir = args.sealed_dir.as_path();
    let lockbox_ledger_path = args.lockbox_ledger.as_path();
    let out = args.out.as_path();

    let manifest_bytes =
        read_file_bounded(&population_dir.join("manifest.json"), limits.max_bytes)?;
    let manifest = NobleNssaT2Manifest::from_bytes(&manifest_bytes, limits)?;
    let public_bytes =
        read_file_bounded(&population_dir.join("public_tasks.json"), limits.max_bytes)?;
    if sha256_hex(&public_bytes) != manifest.public_tasks_sha256 {
        return Err("public_tasks.json sha256 mismatch against manifest".into());
    }
    verify_noble_nssa_t2_public_zero_leak(&public_bytes, Some(&manifest), limits)?;

    let sealed_bytes =
        read_file_bounded(&sealed_dir.join("sealed_contracts.json"), limits.max_bytes)?;
    if sha256_hex(&sealed_bytes) != manifest.sealed_contracts_sha256 {
        return Err("sealed_contracts.json sha256 mismatch against manifest".into());
    }
    let sealed = parse_noble_nssa_t2_sealed_contracts_bytes(&sealed_bytes, limits)?;

    let ledger_bytes = read_file_bounded(lockbox_ledger_path, limits.max_bytes)?;
    let ledger = LockboxLedger::from_json_bytes(&ledger_bytes, limits)?;
    if ledger.is_consumed(&manifest.lockbox_id)
        || ledger
            .consumed_population(&manifest.population_id)
            .is_some()
    {
        return Err(format!(
            "E_LOCKBOX_REPLAY_REFUSED: lockbox `{}` (population `{}`) is single-use and already consumed; 2nd replay refused",
            manifest.lockbox_id, manifest.population_id
        ));
    }

    let sub_bytes = read_file_bounded(&args.submission, limits.max_bytes)?;
    let sub_sha = sha256_hex(&sub_bytes);
    let submission = PyAlgoSubmission::from_bytes(&sub_bytes, limits)?;
    let consumed_at = args.timestamp.clone().unwrap_or_else(utc_now_rfc3339);

    let mut outcomes_by_arm = std::collections::BTreeMap::new();
    for arm in &submission.arms {
        let code_map: std::collections::BTreeMap<&str, &str> = arm
            .responses
            .iter()
            .map(|r| (r.task_id.as_str(), r.code.as_str()))
            .collect();
        let outcomes = eval_noble_nssa_arm_sandboxed(&sealed, &code_map)?;
        outcomes_by_arm.insert(arm.arm_id.clone(), outcomes);
    }

    let bundle = grade_noble_nssa_t2_outcomes(
        &manifest,
        &sealed,
        &submission,
        &outcomes_by_arm,
        &ledger,
        GradeAttempt {
            submission_sha256: &sub_sha,
            consumed_at: &consumed_at,
        },
    )?;

    let verdict_str = to_pretty_string(&bundle.aggregate_verdict_json);
    let receipt_str = to_pretty_string(&bundle.receipt_json);
    let ledger_str = to_pretty_string(&bundle.updated_ledger.to_json());
    let summary_md = format!(
        "# Blind Single-Use Noble-NSSA-T2 Lockbox Verdict: `{}`\n\n- **Population:** `{}` (`{}` episodes, `{}` hidden Noble SSA vectors/arm)\n- **Arms graded:** `{}`\n- **Verdict digest:** `{}`\n- **Single-use ledger:** `consumed` at `{}`\n",
        manifest.lockbox_id,
        manifest.population_id,
        manifest.total_episodes,
        manifest.total_hidden_tests,
        submission.arms.len(),
        bundle.verdict_digest_sha256,
        consumed_at,
    );

    fs::create_dir(out).map_err(|e| format!("create new grade dir {}: {e}", out.display()))?;
    if let Err(err) = write_ledger_atomic(lockbox_ledger_path, ledger_str.as_bytes()) {
        let _ = fs::remove_dir(out);
        return Err(err);
    }
    for (name, bytes) in [
        ("aggregate_verdict.json", verdict_str.as_bytes()),
        ("receipt.json", receipt_str.as_bytes()),
        ("summary.md", summary_md.as_bytes()),
    ] {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(out.join(name))
            .map_err(|e| format!("create {name}: {e}"))?;
        f.write_all(bytes)
            .map_err(|e| format!("write {name}: {e}"))?;
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out.join("COMPLETE"))
        .map_err(|e| format!("create COMPLETE: {e}"))?;

    Ok(summary_md)
}

fn run_lint_prompts(population_dir: &Path, out: Option<&Path>) -> Result<(bool, String), String> {
    let limits = lockbox_parse_limits();
    let public_path = if population_dir.is_file() {
        population_dir.to_path_buf()
    } else {
        population_dir.join("public_tasks.json")
    };
    let public_bytes = read_file_bounded(&public_path, limits.max_bytes)?;
    let report = lint_lockbox_pack(&public_bytes, limits)?;
    let json_str = to_pretty_string(&report.to_json());
    let summary_md = report.to_summary_markdown();

    if let Some(out_dir) = out {
        fs::create_dir(out_dir)
            .map_err(|e| format!("create new lint output dir {}: {e}", out_dir.display()))?;
        for (name, bytes) in [
            ("prompt_lint_report.json", json_str.as_bytes()),
            ("summary.md", summary_md.as_bytes()),
        ] {
            let mut f = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(out_dir.join(name))
                .map_err(|e| format!("create {name}: {e}"))?;
            f.write_all(bytes)
                .map_err(|e| format!("write {name}: {e}"))?;
        }
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(out_dir.join("COMPLETE"))
            .map_err(|e| format!("create COMPLETE: {e}"))?;
        Ok((report.passed, summary_md))
    } else {
        Ok((report.passed, json_str))
    }
}

fn run_audit_lockbox_calibration(
    verdict_path: &Path,
    public_tasks_path: Option<&Path>,
    lockbox_ledger_path: Option<&Path>,
    request: &CalibrationAuditRequest,
    out: Option<&Path>,
) -> Result<(bool, String), String> {
    let limits = ParseLimits {
        max_bytes: 64 * 1024 * 1024,
        max_depth: 32,
        max_total_nodes: 4_000_000,
        ..ParseLimits::default()
    };
    let verdict_bytes = read_file_bounded(verdict_path, limits.max_bytes)?;
    let public_tasks_bytes = match public_tasks_path {
        Some(path) => Some(read_file_bounded(path, limits.max_bytes)?),
        None => None,
    };
    let ledger_bytes = match lockbox_ledger_path {
        Some(path) => Some(read_file_bounded(path, limits.max_bytes)?),
        None => None,
    };
    let report = audit_lockbox_calibration(
        &verdict_bytes,
        public_tasks_bytes.as_deref(),
        ledger_bytes.as_deref(),
        request,
        limits,
    )?;
    let json_str = to_pretty_string(&report.to_json());
    let summary_md = report.to_summary_markdown();

    if let Some(out_dir) = out {
        publish_fresh_dir(
            out_dir,
            &[
                ("calibration_audit.json", json_str.as_bytes()),
                ("summary.md", summary_md.as_bytes()),
            ],
        )?;
        Ok((report.calibration_ready, summary_md))
    } else {
        Ok((report.calibration_ready, json_str))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_escape_and_nullable_measurements() {
        assert_eq!(quoted("\"\\\n\u{0000}é"), "\"\\\"\\\\\\n\\u0000é\"");
        assert_eq!(optional::<u64>(None), "null");
    }
}

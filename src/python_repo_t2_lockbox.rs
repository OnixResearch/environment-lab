#![forbid(unsafe_code)]

//! Independent single-use blind external lockbox (`envlab-python-repo-t2-lockbox-v1`)
//! for `K = 4` Cross-Module Stateful Multi-File Python Repository Bug-Fix RSI (`Sprint 75+`).
//!
//! Pure Rust functional core, zero external dependencies, `#![forbid(unsafe_code)]`.
//! Subprocess Python 3 multi-file package verification lives strictly in the imperative CLI
//! shell (`src/main.rs`), which overlays validated `<<<FILE: relpath>>>` candidate patches onto
//! isolated temporary package directories and passes pure per-task outcomes into
//! [`grade_python_repo_t2_outcomes`].
//!
//! Key invariants:
//! - **Independent Cryptographic Seed Domain (`seed_domain = "envlab_python_repo_t2_lockbox_v1"`):**
//!   4 cross-module multi-file Python repository families x `N` cohorts (`--cohorts N`, `4..=32`,
//!   default `8` = 32 blind tasks / `192` hidden multi-step API trace scenarios/arm), generated
//!   from SplitMix64 seeded via SHA-256, 100% disjoint from `rsi-lab`'s Python RNG.
//! - **Zero-Label Router Alignment:**
//!   Each task mirrors the exact package structure (`ledger_pkg`, `dag_pkg`, `quota_pkg`,
//!   `mvcc_pkg`) and prompt layout so an unsupervised TF-IDF router fitted on Tier-1 repos
//!   routes unseen Tier-2 blind lockbox repos with zero label leakage.
//! - **Strictly Stripped Public Export (`expected == {}`, `hidden_tests == []`):**
//!   `public_tasks.json` exposes ONLY `task_id`, `cohort_index`, `episode_index`, `package_name`,
//!   `editable_files`, `fn_name`, `signature`, `is_repo_task: true`, self-contained `prompt`,
//!   `2` `public_checks`, `expected: {}`, and `hidden_tests: []`.
//! - **Multi-Arm Single-Use Grading (2..=16 arms in one pass):**
//!   Grades all submitted arms against the same sealed hidden multi-step repo scenarios in a
//!   single pass, emits strictly aggregate-only verdicts with complete `all_paired_comparisons`
//!   covered by `verdict_digest_sha256`, and refuses any 2nd replay with `E_LOCKBOX_REPLAY_REFUSED`.

use crate::json::{parse_bounded_bytes, to_pretty_string, JsonValue, ParseLimits};
use crate::python_algo_lockbox::{
    GradedPyAlgoBundle, PyAlgoSubmission, SinglePyEvalOutcome, MAX_ARMS,
};
use crate::python_algo_tiered::{CohortCount, GradeAttempt, Rng64, EPISODES_PER_COHORT};
use crate::rsi::{LockboxConsumptionReceipt, LockboxLedger};
use crate::sha256::sha256_hex;
use crate::stats::{evaluate_paired_cohorts, CohortPairedSummary, PairedCounts, PairedTestResult};
use std::collections::{BTreeMap, BTreeSet};

pub const PYTHON_REPO_T2_LOCKBOX_ID: &str = "envlab-python-repo-t2-lockbox-v1";
pub const PYTHON_REPO_T2_SEED_DOMAIN: &str = "envlab_python_repo_t2_lockbox_v1";

pub const PYTHON_REPO_T2_MANIFEST_SCHEMA: &str = "environment-lab.python-repo-t2-manifest.v1";
pub const PYTHON_REPO_T2_PUBLIC_SCHEMA: &str = "environment-lab.python-repo-t2-public-tasks.v1";
pub const PYTHON_REPO_T2_SEALED_SCHEMA: &str = "environment-lab.python-repo-t2-sealed-contracts.v1";
pub const PYTHON_REPO_T2_EXPORT_RECEIPT_SCHEMA: &str =
    "environment-lab.python-repo-t2-export-receipt.v1";
pub const PYTHON_REPO_T2_VERDICT_SCHEMA: &str = "environment-lab.python-repo-t2-verdict.v1";
pub const PYTHON_REPO_T2_RECEIPT_SCHEMA: &str = "environment-lab.python-repo-t2-receipt.v1";

pub const REPO_PUBLIC_SCENARIOS_PER_TASK: usize = 2;
pub const REPO_HIDDEN_SCENARIOS_PER_TASK: usize = 6;

pub const FAMILY_REPO_T2_LEDGER: &str = "envlab_repo_t2_ledger_savepoints";
pub const FAMILY_REPO_T2_DAG: &str = "envlab_repo_t2_dag_cancellation";
pub const FAMILY_REPO_T2_QUOTA: &str = "envlab_repo_t2_quota_leases";
pub const FAMILY_REPO_T2_MVCC: &str = "envlab_repo_t2_mvcc_compaction";

pub const ALL_REPO_T2_FAMILIES: [&str; 4] = [
    FAMILY_REPO_T2_LEDGER,
    FAMILY_REPO_T2_DAG,
    FAMILY_REPO_T2_QUOTA,
    FAMILY_REPO_T2_MVCC,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepoT2Family {
    LedgerSavepoints,
    DagCancellation,
    QuotaLeases,
    MvccCompaction,
}

impl RepoT2Family {
    pub const ALL: [Self; EPISODES_PER_COHORT] = [
        Self::LedgerSavepoints,
        Self::DagCancellation,
        Self::QuotaLeases,
        Self::MvccCompaction,
    ];

    pub const fn family_id(self) -> &'static str {
        match self {
            Self::LedgerSavepoints => FAMILY_REPO_T2_LEDGER,
            Self::DagCancellation => FAMILY_REPO_T2_DAG,
            Self::QuotaLeases => FAMILY_REPO_T2_QUOTA,
            Self::MvccCompaction => FAMILY_REPO_T2_MVCC,
        }
    }

    pub const fn package_name(self) -> &'static str {
        match self {
            Self::LedgerSavepoints => "ledger_pkg",
            Self::DagCancellation => "dag_pkg",
            Self::QuotaLeases => "quota_pkg",
            Self::MvccCompaction => "mvcc_pkg",
        }
    }

    pub const fn entry_module(self) -> &'static str {
        match self {
            Self::LedgerSavepoints => "ledger_pkg.runner",
            Self::DagCancellation => "dag_pkg.runner",
            Self::QuotaLeases => "quota_pkg.runner",
            Self::MvccCompaction => "mvcc_pkg.runner",
        }
    }

    pub const fn entry_fn(self) -> &'static str {
        match self {
            Self::LedgerSavepoints => "run_ledger_t2_ops",
            Self::DagCancellation => "run_dag_t2_builds",
            Self::QuotaLeases => "run_quota_t2_ops",
            Self::MvccCompaction => "run_mvcc_t2_ops",
        }
    }

    pub const fn editable_files(self) -> [&'static str; 2] {
        match self {
            Self::LedgerSavepoints => ["ledger_pkg/policy.py", "ledger_pkg/ops.py"],
            Self::DagCancellation => ["dag_pkg/cache.py", "dag_pkg/scheduler.py"],
            Self::QuotaLeases => ["quota_pkg/rules.py", "quota_pkg/limiter.py"],
            Self::MvccCompaction => ["mvcc_pkg/wal.py", "mvcc_pkg/store.py"],
        }
    }

    pub const fn signature(self) -> &'static str {
        match self {
            Self::LedgerSavepoints => {
                "<<<FILE: ledger_pkg/policy.py>>> + <<<FILE: ledger_pkg/ops.py>>>"
            }
            Self::DagCancellation => {
                "<<<FILE: dag_pkg/cache.py>>> + <<<FILE: dag_pkg/scheduler.py>>>"
            }
            Self::QuotaLeases => {
                "<<<FILE: quota_pkg/rules.py>>> + <<<FILE: quota_pkg/limiter.py>>>"
            }
            Self::MvccCompaction => "<<<FILE: mvcc_pkg/wal.py>>> + <<<FILE: mvcc_pkg/store.py>>>",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RepoScenario {
    pub ops: JsonValue,
    pub expected: JsonValue,
}

impl RepoScenario {
    pub fn to_json(&self) -> JsonValue {
        let mut m = BTreeMap::new();
        m.insert("ops".into(), self.ops.clone());
        m.insert("expected".into(), self.expected.clone());
        JsonValue::Object(m)
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, String> {
        let obj = v.as_object().ok_or("repo scenario must be JSON object")?;
        let ops = obj.get("ops").ok_or("repo scenario missing `ops`")?.clone();
        let expected = obj
            .get("expected")
            .ok_or("repo scenario missing `expected`")?
            .clone();
        Ok(Self { ops, expected })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SealedPyRepoContract {
    pub task_id: String,
    pub cohort_index: usize,
    pub episode_index: usize,
    pub family: String,
    pub package_name: String,
    pub entry_module: String,
    pub entry_fn: String,
    pub signature: String,
    pub base_files: Vec<(String, String)>,
    pub editable_files: Vec<String>,
    pub public_checks: Vec<RepoScenario>,
    pub hidden_tests: Vec<RepoScenario>,
}

impl SealedPyRepoContract {
    pub fn to_json(&self) -> JsonValue {
        let mut m = BTreeMap::new();
        m.insert("task_id".into(), JsonValue::String(self.task_id.clone()));
        m.insert(
            "cohort_index".into(),
            JsonValue::Uint(self.cohort_index as u64),
        );
        m.insert(
            "episode_index".into(),
            JsonValue::Uint(self.episode_index as u64),
        );
        m.insert("family".into(), JsonValue::String(self.family.clone()));
        m.insert(
            "package_name".into(),
            JsonValue::String(self.package_name.clone()),
        );
        m.insert(
            "entry_module".into(),
            JsonValue::String(self.entry_module.clone()),
        );
        m.insert("entry_fn".into(), JsonValue::String(self.entry_fn.clone()));
        m.insert(
            "signature".into(),
            JsonValue::String(self.signature.clone()),
        );
        let bf = self
            .base_files
            .iter()
            .map(|(k, v)| {
                let mut f = BTreeMap::new();
                f.insert("path".into(), JsonValue::String(k.clone()));
                f.insert("content".into(), JsonValue::String(v.clone()));
                JsonValue::Object(f)
            })
            .collect();
        m.insert("base_files".into(), JsonValue::Array(bf));
        m.insert(
            "editable_files".into(),
            JsonValue::Array(
                self.editable_files
                    .iter()
                    .map(|s| JsonValue::String(s.clone()))
                    .collect(),
            ),
        );
        m.insert(
            "public_checks".into(),
            JsonValue::Array(
                self.public_checks
                    .iter()
                    .map(RepoScenario::to_json)
                    .collect(),
            ),
        );
        m.insert(
            "hidden_tests".into(),
            JsonValue::Array(
                self.hidden_tests
                    .iter()
                    .map(RepoScenario::to_json)
                    .collect(),
            ),
        );
        JsonValue::Object(m)
    }

    pub fn from_json(v: &JsonValue) -> Result<Self, String> {
        let obj = v.as_object().ok_or("sealed repo contract must be object")?;
        let bf_arr = obj
            .get("base_files")
            .and_then(JsonValue::as_array)
            .ok_or("sealed repo contract missing `base_files`")?;
        let mut base_files = Vec::with_capacity(bf_arr.len());
        for item in bf_arr {
            let f = item.as_object().ok_or("base_files entry must be object")?;
            base_files.push((req_str(f, "path")?, req_str(f, "content")?));
        }
        let ed_arr = obj
            .get("editable_files")
            .and_then(JsonValue::as_array)
            .ok_or("sealed repo contract missing `editable_files`")?;
        let mut editable_files = Vec::with_capacity(ed_arr.len());
        for item in ed_arr {
            let s = item
                .as_str()
                .ok_or("editable_files entries must be strings")?;
            editable_files.push(s.to_string());
        }
        let pub_arr = obj
            .get("public_checks")
            .and_then(JsonValue::as_array)
            .ok_or("sealed repo contract missing `public_checks`")?;
        let mut public_checks = Vec::with_capacity(pub_arr.len());
        for item in pub_arr {
            public_checks.push(RepoScenario::from_json(item)?);
        }
        let hid_arr = obj
            .get("hidden_tests")
            .and_then(JsonValue::as_array)
            .ok_or("sealed repo contract missing `hidden_tests`")?;
        let mut hidden_tests = Vec::with_capacity(hid_arr.len());
        for item in hid_arr {
            hidden_tests.push(RepoScenario::from_json(item)?);
        }
        Ok(Self {
            task_id: req_str(obj, "task_id")?,
            cohort_index: req_usize(obj, "cohort_index")?,
            episode_index: req_usize(obj, "episode_index")?,
            family: req_str(obj, "family")?,
            package_name: req_str(obj, "package_name")?,
            entry_module: req_str(obj, "entry_module")?,
            entry_fn: req_str(obj, "entry_fn")?,
            signature: req_str(obj, "signature")?,
            base_files,
            editable_files,
            public_checks,
            hidden_tests,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PyRepoT2Manifest {
    pub schema_version: String,
    pub lockbox_id: String,
    pub population_id: String,
    pub seed_domain: String,
    pub cohort_count: usize,
    pub episodes_per_cohort: usize,
    pub total_episodes: usize,
    pub hidden_tests_per_task: usize,
    pub total_hidden_tests: usize,
    pub cohort_seeds: Vec<u64>,
    pub public_tasks_sha256: String,
    pub sealed_contracts_sha256: String,
}

impl PyRepoT2Manifest {
    pub fn to_json(&self) -> JsonValue {
        let mut m = BTreeMap::new();
        m.insert(
            "schema_version".into(),
            JsonValue::String(self.schema_version.clone()),
        );
        m.insert(
            "lockbox_id".into(),
            JsonValue::String(self.lockbox_id.clone()),
        );
        m.insert(
            "population_id".into(),
            JsonValue::String(self.population_id.clone()),
        );
        m.insert(
            "seed_domain".into(),
            JsonValue::String(self.seed_domain.clone()),
        );
        m.insert(
            "cohort_count".into(),
            JsonValue::Uint(self.cohort_count as u64),
        );
        m.insert(
            "episodes_per_cohort".into(),
            JsonValue::Uint(self.episodes_per_cohort as u64),
        );
        m.insert(
            "total_episodes".into(),
            JsonValue::Uint(self.total_episodes as u64),
        );
        m.insert(
            "hidden_tests_per_task".into(),
            JsonValue::Uint(self.hidden_tests_per_task as u64),
        );
        m.insert(
            "total_hidden_tests".into(),
            JsonValue::Uint(self.total_hidden_tests as u64),
        );
        m.insert(
            "cohort_seeds".into(),
            JsonValue::Array(
                self.cohort_seeds
                    .iter()
                    .copied()
                    .map(JsonValue::Uint)
                    .collect(),
            ),
        );
        m.insert(
            "public_tasks_sha256".into(),
            JsonValue::String(self.public_tasks_sha256.clone()),
        );
        m.insert(
            "sealed_contracts_sha256".into(),
            JsonValue::String(self.sealed_contracts_sha256.clone()),
        );
        JsonValue::Object(m)
    }

    pub fn from_bytes(bytes: &[u8], limits: ParseLimits) -> Result<Self, String> {
        let v = parse_bounded_bytes(bytes, limits).map_err(|e| e.to_string())?;
        let obj = v.as_object().ok_or("manifest must be JSON object")?;
        let schema_version = req_str(obj, "schema_version")?;
        if schema_version != PYTHON_REPO_T2_MANIFEST_SCHEMA {
            return Err(format!(
                "unsupported python-repo-t2 manifest schema `{schema_version}`"
            ));
        }
        let seeds_arr = obj
            .get("cohort_seeds")
            .and_then(JsonValue::as_array)
            .ok_or("manifest missing `cohort_seeds`")?;
        let mut cohort_seeds = Vec::with_capacity(seeds_arr.len());
        for s in seeds_arr {
            match s {
                JsonValue::Uint(u) => cohort_seeds.push(*u),
                JsonValue::Int(i) if *i >= 0 => cohort_seeds.push(*i as u64),
                _ => return Err("cohort_seeds must contain non-negative integers".into()),
            }
        }
        let m = Self {
            schema_version,
            lockbox_id: req_str(obj, "lockbox_id")?,
            population_id: req_str(obj, "population_id")?,
            seed_domain: req_str(obj, "seed_domain")?,
            cohort_count: req_usize(obj, "cohort_count")?,
            episodes_per_cohort: req_usize(obj, "episodes_per_cohort")?,
            total_episodes: req_usize(obj, "total_episodes")?,
            hidden_tests_per_task: req_usize(obj, "hidden_tests_per_task")?,
            total_hidden_tests: req_usize(obj, "total_hidden_tests")?,
            cohort_seeds,
            public_tasks_sha256: req_str(obj, "public_tasks_sha256")?,
            sealed_contracts_sha256: req_str(obj, "sealed_contracts_sha256")?,
        };
        if m.seed_domain != PYTHON_REPO_T2_SEED_DOMAIN {
            return Err(format!(
                "manifest seed_domain `{}` != `{PYTHON_REPO_T2_SEED_DOMAIN}`",
                m.seed_domain
            ));
        }
        let cohorts = CohortCount::new(m.cohort_count)?;
        if m.episodes_per_cohort != EPISODES_PER_COHORT
            || m.total_episodes != cohorts.total_episodes()
            || m.hidden_tests_per_task != REPO_HIDDEN_SCENARIOS_PER_TASK
            || m.total_hidden_tests != m.total_episodes * REPO_HIDDEN_SCENARIOS_PER_TASK
            || m.cohort_seeds.len() != m.cohort_count
        {
            return Err("python-repo-t2 manifest shape inconsistency".into());
        }
        Ok(m)
    }
}

pub struct GeneratedPyRepoT2Lockbox {
    pub manifest: PyRepoT2Manifest,
    pub public_tasks_json: JsonValue,
    pub sealed_contracts_json: JsonValue,
    pub initial_ledger: LockboxLedger,
}

// ---------------------------------------------------------------------------
// Python-repr formatter for prompt examples (matches `repofix_tasks.py`)
// ---------------------------------------------------------------------------

fn json_to_py_repr(v: &JsonValue) -> String {
    match v {
        JsonValue::Null => "None".into(),
        JsonValue::Bool(b) => {
            if *b {
                "True".into()
            } else {
                "False".into()
            }
        }
        JsonValue::Int(i) => i.to_string(),
        JsonValue::Uint(u) => u.to_string(),
        JsonValue::Float(f) => format!("{f}"),
        JsonValue::String(s) => {
            let escaped = s.replace('\\', "\\\\").replace('\'', "\\'");
            format!("'{escaped}'")
        }
        JsonValue::Array(arr) => {
            let parts: Vec<String> = arr.iter().map(json_to_py_repr).collect();
            format!("[{}]", parts.join(", "))
        }
        JsonValue::Object(obj) => {
            let parts: Vec<String> = obj
                .iter()
                .map(|(k, val)| format!("'{k}': {}", json_to_py_repr(val)))
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
    }
}

fn format_repo_prompt(
    title: &str,
    bullets: &[String],
    base_files: &[(String, String)],
    editable_files: &[String],
    public_checks: &[RepoScenario],
) -> String {
    let mut lines = Vec::new();
    lines.push(format!("Repository Bug-Fix Task: {title}"));
    lines.push(String::new());
    lines.push("Required Stateful Invariants:".into());
    for b in bullets {
        lines.push(format!("- {b}"));
    }
    lines.push(String::new());
    lines.push(format!(
        "Editable file(s) to repair: {}",
        editable_files.join(", ")
    ));
    lines.push(
        "Current repository files (READ-ONLY files stay unchanged; EDITABLE file(s) contain bugs):"
            .into(),
    );
    for (rel, content) in base_files {
        if rel.ends_with("__init__.py") && content.trim().is_empty() {
            continue;
        }
        let tag = if editable_files.iter().any(|e| e == rel) {
            "EDITABLE"
        } else {
            "READ-ONLY"
        };
        lines.push(format!(
            "\n[{tag}] <<<FILE: {rel}>>>\n{}\n<<<END_FILE>>>",
            content.trim_end()
        ));
    }
    lines.push(
        "\nPublic verification scenarios (expected traces from the fixed repository):".into(),
    );
    for (idx, sc) in public_checks.iter().enumerate() {
        lines.push(format!(
            "Scenario {idx}: ops={}\nExpected={}",
            json_to_py_repr(&sc.ops),
            json_to_py_repr(&sc.expected)
        ));
    }
    lines.push(
        "\nEmit ONLY the repaired editable file(s) using exact `<<<FILE: relpath>>>` and `<<<END_FILE>>>` blocks \
(no prose outside blocks). Keep all signatures and relative imports intact."
            .into(),
    );
    lines.join("\n")
}

struct BuiltRepoInstance {
    prompt: String,
    base_files: Vec<(String, String)>,
    editable_files: Vec<String>,
    public_checks: Vec<RepoScenario>,
    hidden_tests: Vec<RepoScenario>,
    #[cfg(test)]
    reference_patch: String,
}

// ===========================================================================
// Family 0: Cross-Module Transactional Ledger (`ledger_pkg`)
// ===========================================================================

#[derive(Clone)]
struct LedgerAccount {
    balance: i64,
    held: i64,
}

#[derive(Clone)]
struct LedgerHold {
    acct: String,
    amount: i64,
    created_ts: i64,
    status: String,
}

#[derive(Clone)]
struct LedgerTx {
    src: String,
    dst: String,
    amount: i64,
    fee: i64,
    reversed: bool,
}

#[derive(Clone)]
struct LedgerSnap {
    accounts: BTreeMap<String, LedgerAccount>,
    holds: BTreeMap<String, LedgerHold>,
    txs: BTreeMap<String, LedgerTx>,
    seen_keys: BTreeMap<String, (String, i64)>,
    fee_revenue: i64,
}

#[allow(clippy::too_many_arguments)]
fn sim_ledger_t2(
    ops: &[JsonValue],
    base_bps: i64,
    high_bps: i64,
    tier_cut: i64,
    min_fee: i64,
    overdraft: i64,
    hold_ttl: i64,
    refund_pct: i64,
) -> JsonValue {
    let mut accounts: BTreeMap<String, LedgerAccount> = BTreeMap::new();
    let mut holds: BTreeMap<String, LedgerHold> = BTreeMap::new();
    let mut txs: BTreeMap<String, LedgerTx> = BTreeMap::new();
    let mut seen_keys: BTreeMap<String, (String, i64)> = BTreeMap::new();
    let mut fee_revenue: i64 = 0;
    let mut savepoints: Vec<(String, LedgerSnap)> = Vec::new();
    let mut trace: Vec<JsonValue> = Vec::new();

    let compute_fee = |amt: i64| -> i64 {
        if amt <= 0 {
            return 0;
        }
        let lo = amt.min(tier_cut);
        let hi = (amt - tier_cut).max(0);
        let raw = (lo * base_bps + hi * high_bps + 9999) / 10000;
        raw.max(min_fee)
    };
    let avail = |bal: i64, held: i64| -> i64 { bal - held + overdraft };
    let expire = |now_ts: i64,
                  holds: &mut BTreeMap<String, LedgerHold>,
                  accounts: &mut BTreeMap<String, LedgerAccount>| {
        for h in holds.values_mut() {
            if h.status == "OPEN" && (now_ts - h.created_ts) >= hold_ttl {
                h.status = "EXPIRED".into();
                let a = accounts.entry(h.acct.clone()).or_insert(LedgerAccount {
                    balance: 0,
                    held: 0,
                });
                a.held -= h.amount;
            }
        }
    };

    let pair_json = |s: &str, v: i64| -> JsonValue {
        JsonValue::Array(vec![JsonValue::String(s.into()), JsonValue::Int(v)])
    };

    for op in ops {
        let arr = op.as_array().expect("ledger op array");
        let kind = arr[0].as_str().expect("ledger kind");
        match kind {
            "dep" => {
                let acct = arr[2].as_str().expect("acct");
                let amt = j_i64(&arr[3]);
                let ts = j_i64(&arr[4]);
                expire(ts, &mut holds, &mut accounts);
                let a = accounts.entry(acct.into()).or_insert(LedgerAccount {
                    balance: 0,
                    held: 0,
                });
                a.balance += amt;
                trace.push(pair_json("OK", a.balance));
            }
            "hold" => {
                let hid = arr[2].as_str().expect("hid");
                let acct = arr[3].as_str().expect("acct");
                let amt = j_i64(&arr[4]);
                let ts = j_i64(&arr[5]);
                expire(ts, &mut holds, &mut accounts);
                let a = accounts.entry(acct.into()).or_insert(LedgerAccount {
                    balance: 0,
                    held: 0,
                });
                let av = avail(a.balance, a.held);
                if holds.contains_key(hid) {
                    trace.push(pair_json("ERR_HOLD", a.held));
                } else if av < amt {
                    trace.push(pair_json("ERR_FUNDS", av));
                } else {
                    a.held += amt;
                    holds.insert(
                        hid.into(),
                        LedgerHold {
                            acct: acct.into(),
                            amount: amt,
                            created_ts: ts,
                            status: "OPEN".into(),
                        },
                    );
                    trace.push(pair_json("OK", a.held));
                }
            }
            "cap" => {
                let key = arr[1].as_str().expect("key");
                let tx_id = arr[2].as_str().expect("tx_id");
                let hid = arr[3].as_str().expect("hid");
                let dst = arr[4].as_str().expect("dst");
                let cap_amt = j_i64(&arr[5]);
                let ts = j_i64(&arr[6]);
                expire(ts, &mut holds, &mut accounts);
                if let Some((st, val)) = seen_keys.get(key) {
                    trace.push(pair_json(st, *val));
                    continue;
                }
                let valid = holds
                    .get(hid)
                    .map(|h| h.status == "OPEN" && cap_amt <= h.amount && cap_amt > 0)
                    .unwrap_or(false);
                if !valid {
                    trace.push(pair_json("ERR_HOLD", 0));
                    continue;
                }
                let (h_acct, h_amt) = {
                    let h = holds.get(hid).expect("hold exists");
                    (h.acct.clone(), h.amount)
                };
                accounts.entry(h_acct.clone()).or_insert(LedgerAccount {
                    balance: 0,
                    held: 0,
                });
                accounts.entry(dst.into()).or_insert(LedgerAccount {
                    balance: 0,
                    held: 0,
                });
                let fee = compute_fee(cap_amt);
                let av = {
                    let s = accounts.get(&h_acct).expect("src");
                    avail(s.balance, s.held - h_amt)
                };
                if av < cap_amt + fee {
                    trace.push(pair_json("ERR_FUNDS", av));
                    continue;
                }
                let new_bal = {
                    let s = accounts.get_mut(&h_acct).expect("src");
                    s.held -= h_amt;
                    s.balance -= cap_amt + fee;
                    s.balance
                };
                accounts.get_mut(dst).expect("dst").balance += cap_amt;
                fee_revenue += fee;
                holds.get_mut(hid).expect("hold").status = "CAPTURED".into();
                txs.insert(
                    tx_id.into(),
                    LedgerTx {
                        src: h_acct,
                        dst: dst.into(),
                        amount: cap_amt,
                        fee,
                        reversed: false,
                    },
                );
                seen_keys.insert(key.into(), ("OK".into(), new_bal));
                trace.push(pair_json("OK", new_bal));
            }
            "rev" => {
                let key = arr[1].as_str().expect("key");
                let tx_id = arr[2].as_str().expect("tx_id");
                let ts = j_i64(&arr[3]);
                expire(ts, &mut holds, &mut accounts);
                if let Some((st, val)) = seen_keys.get(key) {
                    trace.push(pair_json(st, *val));
                    continue;
                }
                let tx_opt = txs.get(tx_id).cloned();
                let Some(tx) = tx_opt else {
                    trace.push(pair_json("ERR_TX", 0));
                    continue;
                };
                if tx.reversed {
                    trace.push(pair_json("ERR_TX", 0));
                    continue;
                }
                accounts.entry(tx.src.clone()).or_insert(LedgerAccount {
                    balance: 0,
                    held: 0,
                });
                accounts.entry(tx.dst.clone()).or_insert(LedgerAccount {
                    balance: 0,
                    held: 0,
                });
                let av = {
                    let d = accounts.get(&tx.dst).expect("dst");
                    avail(d.balance, d.held)
                };
                if av < tx.amount {
                    trace.push(pair_json("ERR_FUNDS", av));
                    continue;
                }
                let refund = (tx.fee * refund_pct) / 100;
                accounts.get_mut(&tx.dst).expect("dst").balance -= tx.amount;
                let new_src_bal = {
                    let s = accounts.get_mut(&tx.src).expect("src");
                    s.balance += tx.amount + refund;
                    s.balance
                };
                fee_revenue -= refund;
                txs.get_mut(tx_id).expect("tx").reversed = true;
                seen_keys.insert(key.into(), ("OK".into(), new_src_bal));
                trace.push(pair_json("OK", new_src_bal));
            }
            "sp" => {
                let name = arr[1].as_str().expect("name");
                let ts = j_i64(&arr[2]);
                expire(ts, &mut holds, &mut accounts);
                savepoints.push((
                    name.into(),
                    LedgerSnap {
                        accounts: accounts.clone(),
                        holds: holds.clone(),
                        txs: txs.clone(),
                        seen_keys: seen_keys.clone(),
                        fee_revenue,
                    },
                ));
                trace.push(pair_json("OK", savepoints.len() as i64));
            }
            "rb" => {
                let name = arr[1].as_str().expect("name");
                let ts = j_i64(&arr[2]);
                let found = savepoints.iter().rposition(|(n, _)| n == name);
                if let Some(idx) = found {
                    let snap = savepoints[idx].1.clone();
                    accounts = snap.accounts;
                    holds = snap.holds;
                    txs = snap.txs;
                    seen_keys = snap.seen_keys;
                    fee_revenue = snap.fee_revenue;
                    savepoints.truncate(idx);
                    expire(ts, &mut holds, &mut accounts);
                    trace.push(pair_json("OK", savepoints.len() as i64));
                } else {
                    trace.push(pair_json("ERR_SP", savepoints.len() as i64));
                }
            }
            "snap" => {
                let ts = j_i64(&arr[1]);
                expire(ts, &mut holds, &mut accounts);
                let mut m = BTreeMap::new();
                for (k, v) in &accounts {
                    m.insert(format!("{k}:bal"), JsonValue::Int(v.balance));
                    m.insert(format!("{k}:held"), JsonValue::Int(v.held));
                }
                m.insert("fees".into(), JsonValue::Int(fee_revenue));
                let open_h = holds.values().filter(|h| h.status == "OPEN").count() as i64;
                m.insert("open_holds".into(), JsonValue::Int(open_h));
                trace.push(JsonValue::Object(m));
            }
            other => panic!("unknown ledger op {other}"),
        }
    }
    JsonValue::Array(trace)
}

fn gen_ledger_t2(rng: &mut Rng64) -> BuiltRepoInstance {
    let base_bps_choices = [80i64, 100, 120, 150];
    let high_delta_choices = [100i64, 150, 200];
    let refund_choices = [50i64, 75, 100];
    let base_bps = base_bps_choices[(rng.next_u64() as usize) % base_bps_choices.len()];
    let high_bps =
        base_bps + high_delta_choices[(rng.next_u64() as usize) % high_delta_choices.len()];
    let tier_cut = rng.range_i64(60, 140);
    let min_fee = rng.range_i64(3, 10);
    let overdraft = rng.range_i64(25, 85);
    let hold_ttl = rng.range_i64(4, 8);
    let refund_pct = refund_choices[(rng.next_u64() as usize) % refund_choices.len()];

    let models_py = r#"from dataclasses import dataclass

@dataclass
class Account:
    balance: int = 0
    held: int = 0

@dataclass
class Hold:
    hold_id: str
    acct: str
    amount: int
    created_ts: int
    status: str = "OPEN"

@dataclass
class TxRecord:
    tx_id: str
    src: str
    dst: str
    amount: int
    fee: int
    reversed: bool = False

class LedgerState:
    def __init__(self) -> None:
        self.accounts: dict[str, Account] = {}
        self.holds: dict[str, Hold] = {}
        self.txs: dict[str, TxRecord] = {}
        self.seen_keys: dict[str, tuple[str, int]] = {}
        self.fee_revenue: int = 0
        self.savepoints: list[tuple[str, dict]] = []

    def acct(self, name: str) -> Account:
        if name not in self.accounts:
            self.accounts[name] = Account()
        return self.accounts[name]

    def snap_dict(self) -> dict[str, int]:
        out = {f"{k}:bal": v.balance for k, v in sorted(self.accounts.items())}
        for k, v in sorted(self.accounts.items()):
            out[f"{k}:held"] = v.held
        out["fees"] = self.fee_revenue
        out["open_holds"] = sum(1 for h in self.holds.values() if h.status == "OPEN")
        return out

    def expire_holds(self, now_ts: int, hold_ttl: int) -> None:
        for h in self.holds.values():
            if h.status == "OPEN" and (now_ts - h.created_ts) >= hold_ttl:
                h.status = "EXPIRED"
                self.acct(h.acct).held -= h.amount
"#
    .to_string();

    let buggy_policy_py = format!(
        r#"BASE_BPS = {base_bps}
HIGH_BPS = {high_bps}
TIER_CUTOFF = {tier_cut}
MIN_FEE = {min_fee}
OVERDRAFT_LIMIT = {overdraft}
HOLD_TTL = {hold_ttl}
REFUND_FEE_PCT = {refund_pct}

def compute_tiered_fee(amount: int) -> int:
    if amount <= 0:
        return 0
    raw = (amount * BASE_BPS + 9999) // 10000
    return raw if raw >= MIN_FEE else MIN_FEE

def compute_reversal_fee_refund(fee: int) -> int:
    return 0

def available_funds(balance: int, held: int) -> int:
    return balance - held + OVERDRAFT_LIMIT
"#
    );

    #[cfg(test)]
    let fixed_policy_py = format!(
        r#"BASE_BPS = {base_bps}
HIGH_BPS = {high_bps}
TIER_CUTOFF = {tier_cut}
MIN_FEE = {min_fee}
OVERDRAFT_LIMIT = {overdraft}
HOLD_TTL = {hold_ttl}
REFUND_FEE_PCT = {refund_pct}

def compute_tiered_fee(amount: int) -> int:
    if amount <= 0:
        return 0
    lo = min(amount, TIER_CUTOFF)
    hi = max(0, amount - TIER_CUTOFF)
    raw = (lo * BASE_BPS + hi * HIGH_BPS + 9999) // 10000
    return raw if raw >= MIN_FEE else MIN_FEE

def compute_reversal_fee_refund(fee: int) -> int:
    return (fee * REFUND_FEE_PCT) // 100

def available_funds(balance: int, held: int) -> int:
    return balance - held + OVERDRAFT_LIMIT
"#
    );

    let buggy_ops_py = r#"from .models import Account, Hold, LedgerState, TxRecord
from .policy import HOLD_TTL, available_funds, compute_reversal_fee_refund

def savepoint(st: LedgerState, name: str, ts: int) -> tuple[str, int]:
    st.expire_holds(ts, HOLD_TTL)
    snap = {
        "accounts": {k: (v.balance, v.held) for k, v in st.accounts.items()},
        "holds": {k: (h.hold_id, h.acct, h.amount, h.created_ts, h.status) for k, h in st.holds.items()},
        "txs": {k: (t.tx_id, t.src, t.dst, t.amount, t.fee, t.reversed) for k, t in st.txs.items()},
        "seen_keys": dict(st.seen_keys),
        "fee_revenue": st.fee_revenue,
    }
    st.savepoints.append((name, snap))
    return ("OK", len(st.savepoints))

def rollback_to(st: LedgerState, name: str, ts: int) -> tuple[str, int]:
    for idx in range(len(st.savepoints) - 1, -1, -1):
        if st.savepoints[idx][0] == name:
            _, snap = st.savepoints[idx]
            st.accounts = {k: Account(b, h) for k, (b, h) in snap["accounts"].items()}
            st.holds = {k: Hold(*vals) for k, vals in snap["holds"].items()}
            st.txs = dict(st.txs)
            st.seen_keys = dict(st.seen_keys)
            st.fee_revenue = snap["fee_revenue"]
            st.savepoints = st.savepoints[:idx]
            return ("OK", len(st.savepoints))
    return ("ERR_SP", len(st.savepoints))

def reverse_tx(st: LedgerState, key: str, tx_id: str, ts: int) -> tuple[str, int]:
    st.expire_holds(ts, HOLD_TTL)
    if key in st.seen_keys:
        return st.seen_keys[key]
    tx = st.txs.get(tx_id)
    if tx is None or tx.reversed:
        return ("ERR_TX", 0)
    src_a, dst_a = st.acct(tx.src), st.acct(tx.dst)
    avail = available_funds(dst_a.balance, dst_a.held)
    if avail < tx.amount:
        return ("ERR_FUNDS", avail)
    refund = compute_reversal_fee_refund(tx.fee)
    dst_a.balance -= tx.amount
    src_a.balance += tx.amount + refund
    st.fee_revenue -= refund
    tx.reversed = True
    res = ("OK", src_a.balance)
    st.seen_keys[key] = res
    return res
"#
    .to_string();

    #[cfg(test)]
    let fixed_ops_py = r#"from .models import Account, Hold, LedgerState, TxRecord
from .policy import HOLD_TTL, available_funds, compute_reversal_fee_refund

def savepoint(st: LedgerState, name: str, ts: int) -> tuple[str, int]:
    st.expire_holds(ts, HOLD_TTL)
    snap = {
        "accounts": {k: (v.balance, v.held) for k, v in st.accounts.items()},
        "holds": {k: (h.hold_id, h.acct, h.amount, h.created_ts, h.status) for k, h in st.holds.items()},
        "txs": {k: (t.tx_id, t.src, t.dst, t.amount, t.fee, t.reversed) for k, t in st.txs.items()},
        "seen_keys": dict(st.seen_keys),
        "fee_revenue": st.fee_revenue,
    }
    st.savepoints.append((name, snap))
    return ("OK", len(st.savepoints))

def rollback_to(st: LedgerState, name: str, ts: int) -> tuple[str, int]:
    for idx in range(len(st.savepoints) - 1, -1, -1):
        if st.savepoints[idx][0] == name:
            _, snap = st.savepoints[idx]
            st.accounts = {k: Account(b, h) for k, (b, h) in snap["accounts"].items()}
            st.holds = {k: Hold(*vals) for k, vals in snap["holds"].items()}
            st.txs = {k: TxRecord(*vals) for k, vals in snap["txs"].items()}
            st.seen_keys = dict(snap["seen_keys"])
            st.fee_revenue = snap["fee_revenue"]
            st.savepoints = st.savepoints[:idx]
            st.expire_holds(ts, HOLD_TTL)
            return ("OK", len(st.savepoints))
    return ("ERR_SP", len(st.savepoints))

def reverse_tx(st: LedgerState, key: str, tx_id: str, ts: int) -> tuple[str, int]:
    st.expire_holds(ts, HOLD_TTL)
    if key in st.seen_keys:
        return st.seen_keys[key]
    tx = st.txs.get(tx_id)
    if tx is None or tx.reversed:
        return ("ERR_TX", 0)
    src_a, dst_a = st.acct(tx.src), st.acct(tx.dst)
    avail = available_funds(dst_a.balance, dst_a.held)
    if avail < tx.amount:
        return ("ERR_FUNDS", avail)
    refund = compute_reversal_fee_refund(tx.fee)
    dst_a.balance -= tx.amount
    src_a.balance += tx.amount + refund
    st.fee_revenue -= refund
    tx.reversed = True
    res = ("OK", src_a.balance)
    st.seen_keys[key] = res
    return res
"#;

    let runner_py = r#"from .models import Hold, LedgerState, TxRecord
from .ops import reverse_tx, rollback_to, savepoint
from .policy import HOLD_TTL, available_funds, compute_tiered_fee

def run_ledger_t2_ops(ops: list[list]) -> list:
    st = LedgerState()
    trace = []
    for op in ops:
        k = op[0]
        if k == "dep":
            st.expire_holds(op[4], HOLD_TTL)
            a = st.acct(op[2])
            a.balance += op[3]
            trace.append(["OK", a.balance])
        elif k == "hold":
            st.expire_holds(op[5], HOLD_TTL)
            a = st.acct(op[3])
            avail = available_funds(a.balance, a.held)
            if op[2] in st.holds:
                trace.append(["ERR_HOLD", a.held])
            elif avail < op[4]:
                trace.append(["ERR_FUNDS", avail])
            else:
                a.held += op[4]
                st.holds[op[2]] = Hold(op[2], op[3], op[4], op[5])
                trace.append(["OK", a.held])
        elif k == "cap":
            st.expire_holds(op[6], HOLD_TTL)
            if op[1] in st.seen_keys:
                trace.append(list(st.seen_keys[op[1]]))
            else:
                h = st.holds.get(op[3])
                if h is None or h.status != "OPEN" or op[5] > h.amount or op[5] <= 0:
                    trace.append(["ERR_HOLD", 0])
                else:
                    src_a, dst_a = st.acct(h.acct), st.acct(op[4])
                    fee = compute_tiered_fee(op[5])
                    avail = available_funds(src_a.balance, src_a.held - h.amount)
                    if avail < op[5] + fee:
                        trace.append(["ERR_FUNDS", avail])
                    else:
                        src_a.held -= h.amount
                        src_a.balance -= op[5] + fee
                        dst_a.balance += op[5]
                        st.fee_revenue += fee
                        h.status = "CAPTURED"
                        st.txs[op[2]] = TxRecord(op[2], h.acct, op[4], op[5], fee)
                        res = ("OK", src_a.balance)
                        st.seen_keys[op[1]] = res
                        trace.append(list(res))
        elif k == "rev":
            trace.append(list(reverse_tx(st, op[1], op[2], op[3])))
        elif k == "sp":
            trace.append(list(savepoint(st, op[1], op[2])))
        elif k == "rb":
            trace.append(list(rollback_to(st, op[1], op[2])))
        elif k == "snap":
            st.expire_holds(op[1], HOLD_TTL)
            trace.append(st.snap_dict())
    return trace
"#
    .to_string();

    let total_sc = REPO_PUBLIC_SCENARIOS_PER_TASK + REPO_HIDDEN_SCENARIOS_PER_TASK;
    let mut scenarios = Vec::with_capacity(total_sc);
    for _ in 0..total_sc {
        let d1 = rng.range_i64(160, 320);
        let h1 = rng.range_i64(tier_cut + 20, tier_cut + 110);
        let cap1 = rng.range_i64(tier_cut + 10, h1 - 5);
        let h2 = rng.range_i64(30, 80);
        let ops_vec = vec![
            j_arr(vec![
                j_str("dep"),
                j_str("k1"),
                j_str("alice"),
                j_int(d1),
                j_int(1),
            ]),
            j_arr(vec![
                j_str("hold"),
                j_str("k2"),
                j_str("h1"),
                j_str("alice"),
                j_int(h1),
                j_int(2),
            ]),
            j_arr(vec![j_str("sp"), j_str("s1"), j_int(2)]),
            j_arr(vec![
                j_str("cap"),
                j_str("k3"),
                j_str("tx1"),
                j_str("h1"),
                j_str("bob"),
                j_int(cap1),
                j_int(3),
            ]),
            j_arr(vec![
                j_str("hold"),
                j_str("k4"),
                j_str("h2"),
                j_str("bob"),
                j_int(h2),
                j_int(3),
            ]),
            j_arr(vec![j_str("rev"), j_str("k5"), j_str("tx1"), j_int(4)]),
            j_arr(vec![j_str("rb"), j_str("s1"), j_int(4)]),
            j_arr(vec![
                j_str("cap"),
                j_str("k3"),
                j_str("tx1"),
                j_str("h1"),
                j_str("bob"),
                j_int(cap1),
                j_int(5),
            ]),
            j_arr(vec![j_str("rev"), j_str("k6"), j_str("tx1"), j_int(5)]),
            j_arr(vec![j_str("rev"), j_str("k6"), j_str("tx1"), j_int(5)]),
            j_arr(vec![j_str("snap"), j_int(5 + hold_ttl)]),
        ];
        let expected = sim_ledger_t2(
            &ops_vec, base_bps, high_bps, tier_cut, min_fee, overdraft, hold_ttl, refund_pct,
        );
        scenarios.push(RepoScenario {
            ops: JsonValue::Array(ops_vec),
            expected,
        });
    }

    let base_files = vec![
        ("ledger_pkg/__init__.py".into(), String::new()),
        ("ledger_pkg/models.py".into(), models_py),
        ("ledger_pkg/policy.py".into(), buggy_policy_py),
        ("ledger_pkg/ops.py".into(), buggy_ops_py),
        ("ledger_pkg/runner.py".into(), runner_py),
    ];
    let editable_files = vec!["ledger_pkg/policy.py".into(), "ledger_pkg/ops.py".into()];
    let bullets = vec![
        format!("In `ledger_pkg/policy.py` -> `compute_tiered_fee(amount)`: charge `BASE_BPS={base_bps}` on `lo = min(amount, TIER_CUTOFF={tier_cut})` and `HIGH_BPS={high_bps}` on `hi = max(0, amount - TIER_CUTOFF)`: `raw = (lo * BASE_BPS + hi * HIGH_BPS + 9999) // 10000`, floored at `MIN_FEE={min_fee}`."),
        format!("In `ledger_pkg/policy.py` -> `compute_reversal_fee_refund(fee)`: return `(fee * REFUND_FEE_PCT) // 100` (`REFUND_FEE_PCT={refund_pct}`)."),
        "In `ledger_pkg/ops.py` -> `savepoint` & `rollback_to`: snapshot and restore ALL 5 fields (`accounts`, `holds`, `txs` as `TxRecord(*vals)`, `seen_keys` as `dict(...)`, `fee_revenue`), truncate `st.savepoints = st.savepoints[:idx]`, and call `st.expire_holds(ts, HOLD_TTL)` after restoring.".into(),
        "In `ledger_pkg/ops.py` -> `reverse_tx`: check `if key in st.seen_keys: return st.seen_keys[key]` IMMEDIATELY after `expire_holds` (before checking `tx.reversed`).".into(),
    ];
    let public_checks = scenarios[..REPO_PUBLIC_SCENARIOS_PER_TASK].to_vec();
    let hidden_tests = scenarios[REPO_PUBLIC_SCENARIOS_PER_TASK..].to_vec();
    let prompt = format_repo_prompt(
        "Cross-Module Transactional Ledger with Savepoints & Tiered Fees (`ledger_pkg`)",
        &bullets,
        &base_files,
        &editable_files,
        &public_checks,
    );
    BuiltRepoInstance {
        prompt,
        base_files,
        editable_files,
        public_checks,
        hidden_tests,
        #[cfg(test)]
        reference_patch: format!(
            "<<<FILE: ledger_pkg/policy.py>>>\n{}\n<<<END_FILE>>>\n\n<<<FILE: ledger_pkg/ops.py>>>\n{}\n<<<END_FILE>>>\n",
            fixed_policy_py.trim_end(),
            fixed_ops_py.trim_end()
        ),
    }
}

// ===========================================================================
// Family 1: Cross-Module Incremental DAG Scheduler (`dag_pkg`)
// ===========================================================================

#[derive(Clone)]
struct DagNode {
    deps: Vec<String>,
    priority: i64,
    src_hash: i64,
    pool: String,
    allow_fail: bool,
}

fn dag_artifact_key(
    name: &str,
    src_hash: i64,
    dep_digests: &BTreeMap<String, u32>,
    pool: &str,
    salt: i64,
) -> u32 {
    let name_sum: i64 = name.bytes().map(i64::from).sum();
    let pool_sum: i64 = pool.bytes().map(i64::from).sum();
    let mut acc = ((src_hash * 131 + salt + name_sum + pool_sum * 7) as u64) & 0xFFFF_FFFF;
    for (d, &dig) in dep_digests {
        let d_sum: u64 = d.bytes().map(u64::from).sum();
        acc = (acc
            .wrapping_mul(37)
            .wrapping_add(u64::from(dig))
            .wrapping_add(d_sum))
            & 0xFFFF_FFFF;
    }
    acc as u32
}

fn sim_dag_t2(
    builds: &[JsonValue],
    max_par: usize,
    gpu_cap: usize,
    cache_ttl: i64,
    salt: i64,
) -> JsonValue {
    let mut cache: BTreeMap<String, (u32, u32, i64)> = BTreeMap::new();
    let mut out: Vec<JsonValue> = Vec::new();

    for b in builds {
        let obj = b.as_object().expect("build obj");
        let build_id = j_i64(obj.get("build_id").expect("build_id"));
        let inv_pfx = obj
            .get("invalidate_prefix")
            .and_then(JsonValue::as_str)
            .unwrap_or("");
        if !inv_pfx.is_empty() {
            cache.retain(|k, _| !k.starts_with(inv_pfx));
        }
        let failing: BTreeSet<String> = obj
            .get("failing")
            .and_then(JsonValue::as_array)
            .expect("failing")
            .iter()
            .map(|v| v.as_str().expect("fail name").to_string())
            .collect();
        let mut nodes_map: BTreeMap<String, DagNode> = BTreeMap::new();
        let mut children: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut node_order: Vec<String> = Vec::new();
        for n_val in obj
            .get("nodes")
            .and_then(JsonValue::as_array)
            .expect("nodes")
        {
            let n = n_val.as_object().expect("node obj");
            let name = n
                .get("name")
                .and_then(JsonValue::as_str)
                .expect("name")
                .to_string();
            let deps: Vec<String> = n
                .get("deps")
                .and_then(JsonValue::as_array)
                .expect("deps")
                .iter()
                .map(|d| d.as_str().expect("dep").to_string())
                .collect();
            let priority = j_i64(n.get("priority").expect("priority"));
            let src_hash = j_i64(n.get("src_hash").expect("src_hash"));
            let pool = n
                .get("pool")
                .and_then(JsonValue::as_str)
                .unwrap_or("cpu")
                .to_string();
            let allow_fail = n
                .get("allow_fail")
                .and_then(JsonValue::as_bool)
                .unwrap_or(false);
            children.insert(name.clone(), Vec::new());
            node_order.push(name.clone());
            nodes_map.insert(
                name,
                DagNode {
                    deps,
                    priority,
                    src_hash,
                    pool,
                    allow_fail,
                },
            );
        }
        for nm in &node_order {
            let deps = nodes_map[nm].deps.clone();
            for d in deps {
                children.get_mut(&d).expect("dep child").push(nm.clone());
            }
        }
        let mut indeg: BTreeMap<String, usize> = node_order
            .iter()
            .map(|nm| (nm.clone(), nodes_map[nm].deps.len()))
            .collect();
        let mut ready: Vec<String> = node_order
            .iter()
            .filter(|nm| indeg[*nm] == 0)
            .cloned()
            .collect();
        let mut waves: Vec<JsonValue> = Vec::new();
        let mut built: Vec<JsonValue> = Vec::new();
        let mut cached: Vec<JsonValue> = Vec::new();
        let mut failed: Vec<JsonValue> = Vec::new();
        let mut soft_failed: Vec<JsonValue> = Vec::new();
        let mut cancelled: BTreeSet<String> = BTreeSet::new();
        let mut digests: BTreeMap<String, u32> = BTreeMap::new();

        while !ready.is_empty() {
            ready.retain(|x| !cancelled.contains(x));
            if ready.is_empty() {
                break;
            }
            ready.sort_by(|a, b| {
                let pa = nodes_map[a].priority;
                let pb = nodes_map[b].priority;
                pb.cmp(&pa).then_with(|| a.cmp(b))
            });
            let mut wave = Vec::new();
            let mut rem = Vec::new();
            let mut gpu_used = 0usize;
            for nm in ready {
                let is_gpu = nodes_map[&nm].pool == "gpu";
                if wave.len() >= max_par || (is_gpu && gpu_used >= gpu_cap) {
                    rem.push(nm);
                    continue;
                }
                if is_gpu {
                    gpu_used += 1;
                }
                wave.push(nm);
            }
            ready = rem;
            waves.push(JsonValue::Array(
                wave.iter().map(|s| JsonValue::String(s.clone())).collect(),
            ));
            for name in wave {
                let node = &nodes_map[&name];
                let mut dep_digs = BTreeMap::new();
                for d in &node.deps {
                    dep_digs.insert(d.clone(), digests[d]);
                }
                let key = dag_artifact_key(&name, node.src_hash, &dep_digs, &node.pool, salt);
                if failing.contains(&name) {
                    if node.allow_fail {
                        soft_failed.push(JsonValue::String(name.clone()));
                        digests.insert(name.clone(), key ^ 0x5A5A_5A5A);
                    } else {
                        failed.push(JsonValue::String(name.clone()));
                        let mut stack = children[&name].clone();
                        while let Some(cur) = stack.pop() {
                            if cancelled.insert(cur.clone()) {
                                stack.extend(children[&cur].iter().cloned());
                            }
                        }
                        continue;
                    }
                } else {
                    let hit = cache.get(&name).and_then(|&(k, dig, ts)| {
                        if k == key && (build_id - ts) < cache_ttl {
                            Some(dig)
                        } else {
                            None
                        }
                    });
                    if let Some(dig) = hit {
                        cached.push(JsonValue::String(name.clone()));
                        digests.insert(name.clone(), dig);
                    } else {
                        let dig = key ^ (((node.priority * 17 + 19) as u64 & 0xFFFF_FFFF) as u32);
                        cache.insert(name.clone(), (key, dig, build_id));
                        built.push(JsonValue::String(name.clone()));
                        digests.insert(name.clone(), dig);
                    }
                }
                for ch in &children[&name] {
                    if !cancelled.contains(ch) {
                        let d = indeg.get_mut(ch).expect("indeg");
                        *d -= 1;
                        if *d == 0 {
                            ready.push(ch.clone());
                        }
                    }
                }
            }
        }
        let mut res = BTreeMap::new();
        res.insert("waves".into(), JsonValue::Array(waves));
        res.insert("built".into(), JsonValue::Array(built));
        res.insert("cached".into(), JsonValue::Array(cached));
        res.insert("failed".into(), JsonValue::Array(failed));
        res.insert("soft_failed".into(), JsonValue::Array(soft_failed));
        res.insert(
            "cancelled".into(),
            JsonValue::Array(cancelled.into_iter().map(JsonValue::String).collect()),
        );
        out.push(JsonValue::Object(res));
    }
    JsonValue::Array(out)
}

fn gen_dag_t2(rng: &mut Rng64) -> BuiltRepoInstance {
    let max_par = rng.range_u64(2, 4) as usize;
    let gpu_cap = rng.range_u64(1, 2) as usize;
    let cache_ttl = rng.range_i64(2, 5);
    let salt = rng.range_i64(101, 997);

    let graph_py = r#"from dataclasses import dataclass

@dataclass(frozen=True)
class BuildNode:
    name: str
    deps: tuple[str, ...]
    priority: int
    src_hash: int
    pool: str = "cpu"
    allow_fail: bool = False

class BuildGraph:
    def __init__(self, nodes: list[BuildNode]) -> None:
        self.nodes: dict[str, BuildNode] = {n.name: n for n in nodes}
        self.children: dict[str, list[str]] = {n.name: [] for n in nodes}
        for n in nodes:
            for d in n.deps:
                self.children[d].append(n.name)

    def descendants(self, start: str) -> set[str]:
        seen: set[str] = set()
        stack = list(self.children[start])
        while stack:
            cur = stack.pop()
            if cur not in seen:
                seen.add(cur)
                stack.extend(self.children[cur])
        return seen
"#
    .to_string();

    let buggy_cache_py = format!(
        r#"CACHE_TTL = {cache_ttl}
BUILD_SALT = {salt}

def artifact_key(name: str, src_hash: int, dep_digests: dict[str, int], pool: str) -> int:
    return (src_hash * 131 + BUILD_SALT) & 0xFFFFFFFF

class ArtifactCache:
    def __init__(self) -> None:
        self.entries: dict[str, tuple[int, int, int]] = {{}}

    def lookup(self, name: str, key: int, build_id: int) -> int | None:
        ent = self.entries.get(name)
        if ent is not None and ent[0] == key and (build_id - ent[2]) <= CACHE_TTL:
            return ent[1]
        return None

    def store(self, name: str, key: int, digest: int, build_id: int) -> None:
        self.entries[name] = (key, digest, build_id)

    def invalidate_prefix(self, prefix: str) -> int:
        return 0
"#
    );

    #[cfg(test)]
    let fixed_cache_py = format!(
        r#"CACHE_TTL = {cache_ttl}
BUILD_SALT = {salt}

def artifact_key(name: str, src_hash: int, dep_digests: dict[str, int], pool: str) -> int:
    acc = (src_hash * 131 + BUILD_SALT + sum(ord(c) for c in name) + sum(ord(c) for c in pool) * 7) & 0xFFFFFFFF
    for d in sorted(dep_digests):
        acc = (acc * 37 + dep_digests[d] + sum(ord(c) for c in d)) & 0xFFFFFFFF
    return acc

class ArtifactCache:
    def __init__(self) -> None:
        self.entries: dict[str, tuple[int, int, int]] = {{}}

    def lookup(self, name: str, key: int, build_id: int) -> int | None:
        ent = self.entries.get(name)
        if ent is not None and ent[0] == key and (build_id - ent[2]) < CACHE_TTL:
            return ent[1]
        return None

    def store(self, name: str, key: int, digest: int, build_id: int) -> None:
        self.entries[name] = (key, digest, build_id)

    def invalidate_prefix(self, prefix: str) -> int:
        victims = [k for k in self.entries if k.startswith(prefix)]
        for k in victims:
            del self.entries[k]
        return len(victims)
"#
    );

    let buggy_sched_py = format!(
        r#"from .graph import BuildGraph, BuildNode

MAX_PARALLEL = {max_par}
GPU_CAP = {gpu_cap}

def pick_wave(ready: list[str], graph: BuildGraph) -> tuple[list[str], list[str]]:
    ready.sort(key=lambda nm: (-graph.nodes[nm].priority, nm))
    return ready[:MAX_PARALLEL], ready[MAX_PARALLEL:]

def handle_failure(node: BuildNode, key: int, graph: BuildGraph, digests: dict[str, int], failed: list[str], soft_failed: list[str], cancelled: set[str]) -> bool:
    failed.append(node.name)
    cancelled.update(graph.descendants(node.name))
    return False
"#
    );

    #[cfg(test)]
    let fixed_sched_py = format!(
        r#"from .graph import BuildGraph, BuildNode

MAX_PARALLEL = {max_par}
GPU_CAP = {gpu_cap}

def pick_wave(ready: list[str], graph: BuildGraph) -> tuple[list[str], list[str]]:
    ready.sort(key=lambda nm: (-graph.nodes[nm].priority, nm))
    wave, rem, gpu_used = [], [], 0
    for nm in ready:
        if len(wave) >= MAX_PARALLEL or (graph.nodes[nm].pool == "gpu" and gpu_used >= GPU_CAP):
            rem.append(nm)
            continue
        if graph.nodes[nm].pool == "gpu":
            gpu_used += 1
        wave.append(nm)
    return wave, rem

def handle_failure(node: BuildNode, key: int, graph: BuildGraph, digests: dict[str, int], failed: list[str], soft_failed: list[str], cancelled: set[str]) -> bool:
    if node.allow_fail:
        soft_failed.append(node.name)
        digests[node.name] = (key ^ 0x5A5A5A5A) & 0xFFFFFFFF
        return True
    failed.append(node.name)
    cancelled.update(graph.descendants(node.name))
    return False
"#
    );

    let runner_py = r#"from .cache import ArtifactCache, artifact_key
from .graph import BuildGraph, BuildNode
from .scheduler import handle_failure, pick_wave

def execute_build(cache: ArtifactCache, graph: BuildGraph, failing: set[str], build_id: int, invalidate_prefix: str = "") -> dict:
    if invalidate_prefix:
        cache.invalidate_prefix(invalidate_prefix)
    indeg = {name: len(n.deps) for name, n in graph.nodes.items()}
    ready = [name for name, d in indeg.items() if d == 0]
    waves, built, cached, failed, soft_failed, cancelled = [], [], [], [], [], set()
    digests: dict[str, int] = {}
    while ready:
        ready = [x for x in ready if x not in cancelled]
        if not ready:
            break
        wave, ready = pick_wave(ready, graph)
        waves.append(wave)
        for name in wave:
            node = graph.nodes[name]
            key = artifact_key(name, node.src_hash, {d: digests[d] for d in node.deps}, node.pool)
            if name in failing:
                if not handle_failure(node, key, graph, digests, failed, soft_failed, cancelled):
                    continue
            else:
                hit = cache.lookup(name, key, build_id)
                if hit is not None:
                    cached.append(name)
                    digests[name] = hit
                else:
                    dig = (key ^ (node.priority * 17 + 19)) & 0xFFFFFFFF
                    cache.store(name, key, dig, build_id)
                    built.append(name)
                    digests[name] = dig
            for ch in graph.children[name]:
                if ch not in cancelled:
                    indeg[ch] -= 1
                    if indeg[ch] == 0:
                        ready.append(ch)
    return {"waves": waves, "built": built, "cached": cached, "failed": failed, "soft_failed": soft_failed, "cancelled": sorted(cancelled)}

def run_dag_t2_builds(builds: list[dict]) -> list[dict]:
    cache = ArtifactCache()
    out = []
    for b in builds:
        nodes = [
            BuildNode(n["name"], tuple(n["deps"]), n["priority"], n["src_hash"], n.get("pool", "cpu"), n.get("allow_fail", False))
            for n in b["nodes"]
        ]
        out.append(execute_build(cache, BuildGraph(nodes), set(b["failing"]), b["build_id"], b.get("invalidate_prefix", "")))
    return out
"#
    .to_string();

    let mk_node =
        |name: &str, deps: &[&str], pri: i64, sh: i64, pool: &str, af: bool| -> JsonValue {
            let mut m = BTreeMap::new();
            m.insert("name".into(), j_str(name));
            m.insert(
                "deps".into(),
                j_arr(deps.iter().map(|d| j_str(d)).collect()),
            );
            m.insert("priority".into(), j_int(pri));
            m.insert("src_hash".into(), j_int(sh));
            m.insert("pool".into(), j_str(pool));
            m.insert("allow_fail".into(), JsonValue::Bool(af));
            JsonValue::Object(m)
        };
    let mk_build = |bid: i64, nodes: Vec<JsonValue>, failing: &[&str], inv: &str| -> JsonValue {
        let mut m = BTreeMap::new();
        m.insert("build_id".into(), j_int(bid));
        m.insert("nodes".into(), JsonValue::Array(nodes));
        m.insert(
            "failing".into(),
            j_arr(failing.iter().map(|s| j_str(s)).collect()),
        );
        m.insert("invalidate_prefix".into(), j_str(inv));
        JsonValue::Object(m)
    };

    let total_sc = REPO_PUBLIC_SCENARIOS_PER_TASK + REPO_HIDDEN_SCENARIOS_PER_TASK;
    let mut scenarios = Vec::with_capacity(total_sc);
    for _ in 0..total_sc {
        let h: Vec<i64> = (0..7).map(|_| rng.range_i64(10, 999)).collect();
        let p: Vec<i64> = (0..7).map(|_| rng.range_i64(1, 9)).collect();
        let nodes1 = vec![
            mk_node("core_a", &[], p[0], h[0], "gpu", false),
            mk_node("core_b", &[], p[1], h[1], "gpu", true),
            mk_node("core_c", &[], p[2], h[2], "gpu", false),
            mk_node("mid_d", &["core_a", "core_b"], p[3], h[3], "cpu", false),
            mk_node("mid_e", &["core_c"], p[4], h[4], "cpu", false),
            mk_node("app_f", &["mid_d", "mid_e"], p[5], h[5], "cpu", false),
            mk_node("app_g", &["mid_d"], p[6], h[6], "gpu", false),
        ];
        let nodes2 = vec![
            mk_node("core_a", &[], p[0], h[0] + 13, "gpu", false),
            mk_node("core_b", &[], p[1], h[1], "gpu", true),
            mk_node("core_c", &[], p[2], h[2], "gpu", false),
            mk_node("mid_d", &["core_a", "core_b"], p[3], h[3], "cpu", false),
            mk_node("mid_e", &["core_c"], p[4], h[4], "cpu", false),
            mk_node("app_f", &["mid_d", "mid_e"], p[5], h[5], "cpu", false),
            mk_node("app_g", &["mid_d"], p[6], h[6], "gpu", false),
        ];
        let builds = vec![
            mk_build(1, nodes1, &["core_b"], ""),
            mk_build(2, nodes2.clone(), &[], "mid_"),
            mk_build(2 + cache_ttl, nodes2, &["core_c"], ""),
        ];
        let expected = sim_dag_t2(&builds, max_par, gpu_cap, cache_ttl, salt);
        scenarios.push(RepoScenario {
            ops: JsonValue::Array(builds),
            expected,
        });
    }

    let base_files = vec![
        ("dag_pkg/__init__.py".into(), String::new()),
        ("dag_pkg/graph.py".into(), graph_py),
        ("dag_pkg/cache.py".into(), buggy_cache_py),
        ("dag_pkg/scheduler.py".into(), buggy_sched_py),
        ("dag_pkg/runner.py".into(), runner_py),
    ];
    let editable_files = vec!["dag_pkg/cache.py".into(), "dag_pkg/scheduler.py".into()];
    let bullets = vec![
        format!("In `dag_pkg/cache.py`: `artifact_key(name, src_hash, dep_digests, pool)` computes `acc = (src_hash * 131 + BUILD_SALT + sum(ord(c) for c in name) + sum(ord(c) for c in pool) * 7) & 0xFFFFFFFF`, then for `d` in `sorted(dep_digests)`: `acc = (acc * 37 + dep_digests[d] + sum(ord(c) for c in d)) & 0xFFFFFFFF`; `lookup` uses strict `(build_id - ent[2]) < CACHE_TTL ({cache_ttl})`; `invalidate_prefix` deletes matching entries and returns the count."),
        format!("In `dag_pkg/scheduler.py`: `pick_wave` sorts by `(-priority, name)` and picks up to `MAX_PARALLEL ({max_par})` nodes with at most `GPU_CAP ({gpu_cap})` having `pool == 'gpu'`, returning `(wave, rem)` (overflow gpu nodes deferred to `rem` while still filling cpu slots)."),
        "In `dag_pkg/scheduler.py`: `handle_failure` checks `node.allow_fail`: if True, append `node.name` to `soft_failed`, set `digests[node.name] = (key ^ 0x5A5A5A5A) & 0xFFFFFFFF`, and return `True`; else append to `failed`, cancel `graph.descendants(node.name)`, and return `False`.".into(),
    ];
    let public_checks = scenarios[..REPO_PUBLIC_SCENARIOS_PER_TASK].to_vec();
    let hidden_tests = scenarios[REPO_PUBLIC_SCENARIOS_PER_TASK..].to_vec();
    let prompt = format_repo_prompt(
        "Cross-Module Incremental DAG Scheduler with GPU Pool Caps & Soft-Fail (`dag_pkg`)",
        &bullets,
        &base_files,
        &editable_files,
        &public_checks,
    );
    BuiltRepoInstance {
        prompt,
        base_files,
        editable_files,
        public_checks,
        hidden_tests,
        #[cfg(test)]
        reference_patch: format!(
            "<<<FILE: dag_pkg/cache.py>>>\n{}\n<<<END_FILE>>>\n\n<<<FILE: dag_pkg/scheduler.py>>>\n{}\n<<<END_FILE>>>\n",
            fixed_cache_py.trim_end(),
            fixed_sched_py.trim_end()
        ),
    }
}

// ===========================================================================
// Family 2: Cross-Module Hierarchical Quota Limiter (`quota_pkg`)
// ===========================================================================

fn sim_quota_t2(
    ops: &[JsonValue],
    win: i64,
    child_cap: i64,
    parent_cap: i64,
    lease_ttl: i64,
    hi_weight: i64,
) -> JsonValue {
    let mut last_ts: i64 = 0;
    let mut child_events: BTreeMap<String, Vec<(i64, i64)>> = BTreeMap::new();
    let mut parent_events: BTreeMap<String, Vec<(i64, i64)>> = BTreeMap::new();
    let mut leases: BTreeMap<String, (String, String, i64, i64)> = BTreeMap::new();
    let mut out: Vec<JsonValue> = Vec::new();

    let pair =
        |s: &str, v: i64| JsonValue::Array(vec![JsonValue::String(s.into()), JsonValue::Int(v)]);
    let sweep = |now_ts: i64,
                 ce: &mut BTreeMap<String, Vec<(i64, i64)>>,
                 pe: &mut BTreeMap<String, Vec<(i64, i64)>>,
                 ls: &mut BTreeMap<String, (String, String, i64, i64)>| {
        for v in ce.values_mut() {
            v.retain(|&(t, _)| (now_ts - t) < win);
        }
        for v in pe.values_mut() {
            v.retain(|&(t, _)| (now_ts - t) < win);
        }
        ls.retain(|_, &mut (_, _, _, cts)| (now_ts - cts) < lease_ttl);
    };
    let used = |ten: &str,
                par: &str,
                ce: &BTreeMap<String, Vec<(i64, i64)>>,
                pe: &BTreeMap<String, Vec<(i64, i64)>>,
                ls: &BTreeMap<String, (String, String, i64, i64)>|
     -> (i64, i64) {
        let c_ev: i64 = ce
            .get(ten)
            .map(|v| v.iter().map(|x| x.1).sum())
            .unwrap_or(0);
        let c_ls: i64 = ls.values().filter(|x| x.0 == ten).map(|x| x.2).sum();
        let p_ev: i64 = pe
            .get(par)
            .map(|v| v.iter().map(|x| x.1).sum())
            .unwrap_or(0);
        let p_ls: i64 = ls.values().filter(|x| x.1 == par).map(|x| x.2).sum();
        (c_ev + c_ls, p_ev + p_ls)
    };

    for op in ops {
        let arr = op.as_array().expect("quota op");
        let kind = arr[0].as_str().expect("quota kind");
        match kind {
            "res" => {
                let lid = arr[1].as_str().expect("lid");
                let ten = arr[2].as_str().expect("ten");
                let cost = j_i64(&arr[3]);
                let pri = arr[4].as_str().expect("pri");
                let ts = j_i64(&arr[5]);
                if ts < last_ts {
                    out.push(pair("ERR_CLOCK", last_ts));
                    continue;
                }
                last_ts = ts;
                sweep(ts, &mut child_events, &mut parent_events, &mut leases);
                if leases.contains_key(lid) || cost <= 0 {
                    out.push(pair("ERR_LEASE", 0));
                    continue;
                }
                let eff = if pri == "high" {
                    cost * hi_weight
                } else {
                    cost
                };
                let par = ten.split('/').next().unwrap_or(ten);
                let (cu, pu) = used(ten, par, &child_events, &parent_events, &leases);
                if cu + eff > child_cap {
                    out.push(pair("DENY_CHILD", child_cap - cu));
                    continue;
                }
                if pu + eff > parent_cap {
                    out.push(pair("DENY_PARENT", parent_cap - pu));
                    continue;
                }
                leases.insert(lid.into(), (ten.into(), par.into(), eff, ts));
                out.push(pair(
                    "OK",
                    (child_cap - cu - eff).min(parent_cap - pu - eff),
                ));
            }
            "com" => {
                let lid = arr[1].as_str().expect("lid");
                let ts = j_i64(&arr[2]);
                if ts < last_ts {
                    out.push(pair("ERR_CLOCK", last_ts));
                    continue;
                }
                last_ts = ts;
                sweep(ts, &mut child_events, &mut parent_events, &mut leases);
                if let Some((ten, par, eff, _)) = leases.remove(lid) {
                    child_events.entry(ten.clone()).or_default().push((ts, eff));
                    parent_events
                        .entry(par.clone())
                        .or_default()
                        .push((ts, eff));
                    let (cu, pu) = used(&ten, &par, &child_events, &parent_events, &leases);
                    out.push(pair("OK", (child_cap - cu).min(parent_cap - pu)));
                } else {
                    out.push(pair("ERR_LEASE", 0));
                }
            }
            "rel" => {
                let lid = arr[1].as_str().expect("lid");
                let ts = j_i64(&arr[2]);
                if ts < last_ts {
                    out.push(pair("ERR_CLOCK", last_ts));
                    continue;
                }
                last_ts = ts;
                sweep(ts, &mut child_events, &mut parent_events, &mut leases);
                if let Some((ten, par, _, _)) = leases.remove(lid) {
                    let (cu, pu) = used(&ten, &par, &child_events, &parent_events, &leases);
                    out.push(pair("OK", (child_cap - cu).min(parent_cap - pu)));
                } else {
                    out.push(pair("ERR_LEASE", 0));
                }
            }
            other => panic!("unknown quota op {other}"),
        }
    }
    JsonValue::Array(out)
}

fn gen_quota_t2(rng: &mut Rng64) -> BuiltRepoInstance {
    let win = rng.range_i64(5, 10);
    let child_cap = rng.range_i64(8, 14);
    let parent_cap = child_cap + rng.range_i64(4, 10);
    let lease_ttl = rng.range_i64(3, 6);
    let hi_weight = if (rng.next_u64() & 1) == 0 { 2 } else { 3 };

    let clock_py = r#"class MonotonicClock:
    def __init__(self) -> None:
        self.last_ts: int = 0

    def check_advance(self, ts: int) -> bool:
        if ts < self.last_ts:
            return False
        self.last_ts = ts
        return True

class QuotaBase:
    def __init__(self) -> None:
        self.clock = MonotonicClock()
        self.child_events: dict[str, list[tuple[int, int]]] = {}
        self.parent_events: dict[str, list[tuple[int, int]]] = {}
        self.leases: dict[str, tuple[str, str, int, int]] = {}  # lease_id -> (tenant, parent, eff_cost, created_ts)
"#
    .to_string();

    let buggy_rules_py = format!(
        r#"WINDOW_SIZE = {win}
CHILD_CAP = {child_cap}
PARENT_CAP = {parent_cap}
LEASE_TTL = {lease_ttl}
HIGH_PRI_WEIGHT = {hi_weight}

def in_window(ev_ts: int, now_ts: int) -> bool:
    return (now_ts - ev_ts) <= WINDOW_SIZE

def effective_cost(cost: int, priority: str) -> int:
    return cost

def parent_of(tenant: str) -> str:
    return tenant
"#
    );

    #[cfg(test)]
    let fixed_rules_py = format!(
        r#"WINDOW_SIZE = {win}
CHILD_CAP = {child_cap}
PARENT_CAP = {parent_cap}
LEASE_TTL = {lease_ttl}
HIGH_PRI_WEIGHT = {hi_weight}

def in_window(ev_ts: int, now_ts: int) -> bool:
    return (now_ts - ev_ts) < WINDOW_SIZE

def effective_cost(cost: int, priority: str) -> int:
    return cost * HIGH_PRI_WEIGHT if priority == "high" else cost

def parent_of(tenant: str) -> str:
    return tenant.split("/", 1)[0]
"#
    );

    let buggy_limiter_py = r#"from .clock import QuotaBase
from .rules import CHILD_CAP, LEASE_TTL, PARENT_CAP, effective_cost, in_window, parent_of

class HierarchicalQuotaLimiter(QuotaBase):
    def _sweep(self, now_ts: int) -> None:
        for k in list(self.child_events):
            self.child_events[k] = [(t, c) for t, c in self.child_events[k] if in_window(t, now_ts)]
        for k in list(self.parent_events):
            self.parent_events[k] = [(t, c) for t, c in self.parent_events[k] if in_window(t, now_ts)]

    def _used(self, tenant: str, parent: str) -> tuple[int, int]:
        c_ev = sum(c for _, c in self.child_events.get(tenant, []))
        c_ls = sum(eff for ten, _, eff, _ in self.leases.values() if ten == tenant)
        p_ev = sum(c for _, c in self.parent_events.get(parent, []))
        p_ls = 0
        return c_ev + c_ls, p_ev + p_ls

    def reserve(self, lease_id: str, tenant: str, cost: int, priority: str, ts: int) -> tuple[str, int]:
        if not self.clock.check_advance(ts):
            return ("ERR_CLOCK", self.clock.last_ts)
        self._sweep(ts)
        if lease_id in self.leases or cost <= 0:
            return ("ERR_LEASE", 0)
        eff = effective_cost(cost, priority)
        par = parent_of(tenant)
        c_used, p_used = self._used(tenant, par)
        if c_used + eff > CHILD_CAP:
            return ("DENY_CHILD", CHILD_CAP - c_used)
        if p_used + eff > PARENT_CAP:
            return ("DENY_PARENT", PARENT_CAP - p_used)
        self.leases[lease_id] = (tenant, par, eff, ts)
        return ("OK", min(CHILD_CAP - c_used - eff, PARENT_CAP - p_used - eff))
"#
    .to_string();

    #[cfg(test)]
    let fixed_limiter_py = r#"from .clock import QuotaBase
from .rules import CHILD_CAP, LEASE_TTL, PARENT_CAP, effective_cost, in_window, parent_of

class HierarchicalQuotaLimiter(QuotaBase):
    def _sweep(self, now_ts: int) -> None:
        for k in list(self.child_events):
            self.child_events[k] = [(t, c) for t, c in self.child_events[k] if in_window(t, now_ts)]
        for k in list(self.parent_events):
            self.parent_events[k] = [(t, c) for t, c in self.parent_events[k] if in_window(t, now_ts)]
        for lid in [k for k, (_, _, _, cts) in self.leases.items() if (now_ts - cts) >= LEASE_TTL]:
            del self.leases[lid]

    def _used(self, tenant: str, parent: str) -> tuple[int, int]:
        c_ev = sum(c for _, c in self.child_events.get(tenant, []))
        c_ls = sum(eff for ten, _, eff, _ in self.leases.values() if ten == tenant)
        p_ev = sum(c for _, c in self.parent_events.get(parent, []))
        p_ls = sum(eff for _, par, eff, _ in self.leases.values() if par == parent)
        return c_ev + c_ls, p_ev + p_ls

    def reserve(self, lease_id: str, tenant: str, cost: int, priority: str, ts: int) -> tuple[str, int]:
        if not self.clock.check_advance(ts):
            return ("ERR_CLOCK", self.clock.last_ts)
        self._sweep(ts)
        if lease_id in self.leases or cost <= 0:
            return ("ERR_LEASE", 0)
        eff = effective_cost(cost, priority)
        par = parent_of(tenant)
        c_used, p_used = self._used(tenant, par)
        if c_used + eff > CHILD_CAP:
            return ("DENY_CHILD", CHILD_CAP - c_used)
        if p_used + eff > PARENT_CAP:
            return ("DENY_PARENT", PARENT_CAP - p_used)
        self.leases[lease_id] = (tenant, par, eff, ts)
        return ("OK", min(CHILD_CAP - c_used - eff, PARENT_CAP - p_used - eff))
"#;

    let runner_py = r#"from .limiter import HierarchicalQuotaLimiter
from .rules import CHILD_CAP, PARENT_CAP

def run_quota_t2_ops(ops: list[list]) -> list:
    lim = HierarchicalQuotaLimiter()
    out = []
    for op in ops:
        k = op[0]
        if k == "res":
            out.append(list(lim.reserve(op[1], op[2], op[3], op[4], op[5])))
        elif k == "com":
            if not lim.clock.check_advance(op[2]):
                out.append(["ERR_CLOCK", lim.clock.last_ts])
            else:
                lim._sweep(op[2])
                if op[1] not in lim.leases:
                    out.append(["ERR_LEASE", 0])
                else:
                    ten, par, eff, _ = lim.leases.pop(op[1])
                    lim.child_events.setdefault(ten, []).append((op[2], eff))
                    lim.parent_events.setdefault(par, []).append((op[2], eff))
                    cu, pu = lim._used(ten, par)
                    out.append(["OK", min(CHILD_CAP - cu, PARENT_CAP - pu)])
        elif k == "rel":
            if not lim.clock.check_advance(op[2]):
                out.append(["ERR_CLOCK", lim.clock.last_ts])
            else:
                lim._sweep(op[2])
                if op[1] not in lim.leases:
                    out.append(["ERR_LEASE", 0])
                else:
                    ten, par, _, _ = lim.leases.pop(op[1])
                    cu, pu = lim._used(ten, par)
                    out.append(["OK", min(CHILD_CAP - cu, PARENT_CAP - pu)])
    return out
"#
    .to_string();

    let total_sc = REPO_PUBLIC_SCENARIOS_PER_TASK + REPO_HIDDEN_SCENARIOS_PER_TASK;
    let mut scenarios = Vec::with_capacity(total_sc);
    for _ in 0..total_sc {
        let c1 = rng.range_i64(2, 3i64.max(child_cap / (hi_weight + 1)));
        let c2 = rng.range_i64(3, 4i64.max(child_cap - 2));
        let c3 = rng.range_i64(3, 4i64.max(child_cap - 2));
        let ops_vec = vec![
            j_arr(vec![
                j_str("res"),
                j_str("l1"),
                j_str("orgA/svc1"),
                j_int(c1),
                j_str("high"),
                j_int(1),
            ]),
            j_arr(vec![j_str("com"), j_str("l1"), j_int(2)]),
            j_arr(vec![
                j_str("res"),
                j_str("l2"),
                j_str("orgA/svc2"),
                j_int(c2),
                j_str("normal"),
                j_int(2),
            ]),
            j_arr(vec![
                j_str("res"),
                j_str("l3"),
                j_str("orgA/svc3"),
                j_int(c3),
                j_str("normal"),
                j_int(3),
            ]),
            j_arr(vec![
                j_str("res"),
                j_str("l4"),
                j_str("orgA/svc3"),
                j_int(2),
                j_str("normal"),
                j_int(3),
            ]),
            j_arr(vec![j_str("com"), j_str("l2"), j_int(3 + lease_ttl)]),
            j_arr(vec![
                j_str("res"),
                j_str("l5"),
                j_str("orgA/svc1"),
                j_int(c2),
                j_str("normal"),
                j_int(2 + win),
            ]),
            j_arr(vec![j_str("com"), j_str("l5"), j_int(2 + win + 1)]),
        ];
        let expected = sim_quota_t2(&ops_vec, win, child_cap, parent_cap, lease_ttl, hi_weight);
        scenarios.push(RepoScenario {
            ops: JsonValue::Array(ops_vec),
            expected,
        });
    }

    let base_files = vec![
        ("quota_pkg/__init__.py".into(), String::new()),
        ("quota_pkg/clock.py".into(), clock_py),
        ("quota_pkg/rules.py".into(), buggy_rules_py),
        ("quota_pkg/limiter.py".into(), buggy_limiter_py),
        ("quota_pkg/runner.py".into(), runner_py),
    ];
    let editable_files = vec!["quota_pkg/rules.py".into(), "quota_pkg/limiter.py".into()];
    let bullets = vec![
        format!("In `quota_pkg/rules.py`: `in_window` uses strict `< WINDOW_SIZE ({win})`; `effective_cost` returns `cost * HIGH_PRI_WEIGHT` (`{hi_weight}`) when `priority == 'high'`; `parent_of(tenant)` returns `tenant.split('/', 1)[0]`."),
        format!("In `quota_pkg/limiter.py` -> `_sweep(now_ts)`: also delete expired open leases from `self.leases` where `(now_ts - cts) >= LEASE_TTL ({lease_ttl})`."),
        "In `quota_pkg/limiter.py` -> `_used(tenant, parent)`: also add open parent leases `p_ls = sum(eff for _, par, eff, _ in self.leases.values() if par == parent)` to `p_ev`.".into(),
        format!("In `quota_pkg/limiter.py` -> `reserve`: reject duplicate `lease_id in self.leases` or `cost <= 0` with `('ERR_LEASE', 0)`, and check BOTH `CHILD_CAP={child_cap}` AND `PARENT_CAP={parent_cap}` BEFORE inserting into `self.leases`."),
    ];
    let public_checks = scenarios[..REPO_PUBLIC_SCENARIOS_PER_TASK].to_vec();
    let hidden_tests = scenarios[REPO_PUBLIC_SCENARIOS_PER_TASK..].to_vec();
    let prompt = format_repo_prompt(
        "Cross-Module Hierarchical Quota Limiter with Priority Weights (`quota_pkg`)",
        &bullets,
        &base_files,
        &editable_files,
        &public_checks,
    );
    BuiltRepoInstance {
        prompt,
        base_files,
        editable_files,
        public_checks,
        hidden_tests,
        #[cfg(test)]
        reference_patch: format!(
            "<<<FILE: quota_pkg/rules.py>>>\n{}\n<<<END_FILE>>>\n\n<<<FILE: quota_pkg/limiter.py>>>\n{}\n<<<END_FILE>>>\n",
            fixed_rules_py.trim_end(),
            fixed_limiter_py.trim_end()
        ),
    }
}

// ===========================================================================
// Family 3: Cross-Module MVCC Store with Watermark GC & WAL (`mvcc_pkg`)
// ===========================================================================

#[derive(Clone)]
struct MvccWalRec {
    kind: &'static str,
    tx_id: i64,
    ts: i64,
    key: String,
    value: Option<i64>,
}

struct MvccTx {
    start_ts: i64,
    writes: BTreeMap<String, Option<i64>>,
    active: bool,
}

fn sim_mvcc_t2(ops: &[JsonValue], max_writes: usize, prefix: &str, keep_min: usize) -> JsonValue {
    let mut clock: i64 = 0;
    let mut next_tx_id: i64 = 1;
    let mut versions: BTreeMap<String, Vec<(i64, Option<i64>)>> = BTreeMap::new();
    let mut active_txs: BTreeMap<i64, MvccTx> = BTreeMap::new();
    let mut wal: Vec<MvccWalRec> = Vec::new();
    let mut out: Vec<JsonValue> = Vec::new();

    let get_val = |tx_id: i64,
                   key: &str,
                   active_txs: &BTreeMap<i64, MvccTx>,
                   versions: &BTreeMap<String, Vec<(i64, Option<i64>)>>|
     -> Option<i64> {
        let tx = active_txs.get(&tx_id)?;
        if !tx.active {
            return None;
        }
        if let Some(&v) = tx.writes.get(key) {
            return v;
        }
        if let Some(vers) = versions.get(key) {
            for &(cts, val) in vers.iter().rev() {
                if cts <= tx.start_ts {
                    return val;
                }
            }
        }
        None
    };

    for op in ops {
        let arr = op.as_array().expect("mvcc op");
        let kind = arr[0].as_str().expect("mvcc kind");
        match kind {
            "beg" => {
                let id = next_tx_id;
                next_tx_id += 1;
                active_txs.insert(
                    id,
                    MvccTx {
                        start_ts: clock,
                        writes: BTreeMap::new(),
                        active: true,
                    },
                );
                out.push(JsonValue::Int(id));
            }
            "put" | "del" => {
                let tx_id = j_i64(&arr[1]);
                let key = arr[2].as_str().expect("key");
                let val = if kind == "put" {
                    Some(j_i64(&arr[3]))
                } else {
                    None
                };
                let Some(tx) = active_txs.get_mut(&tx_id) else {
                    out.push(j_str("ERR_TX"));
                    continue;
                };
                if !tx.active {
                    out.push(j_str("ERR_TX"));
                } else if !key.starts_with(prefix) {
                    out.push(j_str("ERR_KEY"));
                } else if !tx.writes.contains_key(key) && tx.writes.len() >= max_writes {
                    out.push(j_str("ERR_LIMIT"));
                } else {
                    tx.writes.insert(key.into(), val);
                    wal.push(MvccWalRec {
                        kind: if val.is_none() { "DEL" } else { "PUT" },
                        tx_id,
                        ts: 0,
                        key: key.into(),
                        value: val,
                    });
                    out.push(j_str("OK"));
                }
            }
            "get" => {
                let tx_id = j_i64(&arr[1]);
                let key = arr[2].as_str().expect("key");
                match get_val(tx_id, key, &active_txs, &versions) {
                    Some(v) => out.push(JsonValue::Int(v)),
                    None => out.push(JsonValue::Null),
                }
            }
            "scan" => {
                let tx_id = j_i64(&arr[1]);
                let pfx = arr[2].as_str().expect("pfx");
                if let Some(tx) = active_txs.get(&tx_id) {
                    if tx.active {
                        let mut keys: BTreeSet<String> = versions.keys().cloned().collect();
                        keys.extend(tx.writes.keys().cloned());
                        let mut rows = Vec::new();
                        for k in keys {
                            if k.starts_with(pfx) {
                                if let Some(v) = get_val(tx_id, &k, &active_txs, &versions) {
                                    rows.push(j_arr(vec![j_str(&k), j_int(v)]));
                                }
                            }
                        }
                        out.push(JsonValue::Array(rows));
                    } else {
                        out.push(JsonValue::Array(Vec::new()));
                    }
                } else {
                    out.push(JsonValue::Array(Vec::new()));
                }
            }
            "com" => {
                let tx_id = j_i64(&arr[1]);
                let Some(tx) = active_txs.get(&tx_id) else {
                    out.push(j_arr(vec![j_str("ERR_TX"), j_int(0)]));
                    continue;
                };
                if !tx.active {
                    out.push(j_arr(vec![j_str("ERR_TX"), j_int(0)]));
                    continue;
                }
                let mut conflict: Option<i64> = None;
                for k in tx.writes.keys() {
                    if let Some(vers) = versions.get(k) {
                        if let Some(&(last_ts, _)) = vers.last() {
                            if last_ts > tx.start_ts {
                                conflict = Some(last_ts);
                                break;
                            }
                        }
                    }
                }
                if let Some(cts) = conflict {
                    active_txs.remove(&tx_id);
                    wal.push(MvccWalRec {
                        kind: "ABORT",
                        tx_id,
                        ts: clock,
                        key: String::new(),
                        value: None,
                    });
                    out.push(j_arr(vec![j_str("ERR_CONFLICT"), j_int(cts)]));
                    continue;
                }
                let tx = active_txs.remove(&tx_id).expect("tx");
                clock += 1;
                let cts = clock;
                for (k, v) in tx.writes {
                    versions.entry(k).or_default().push((cts, v));
                }
                wal.push(MvccWalRec {
                    kind: "COMMIT",
                    tx_id,
                    ts: cts,
                    key: String::new(),
                    value: None,
                });
                out.push(j_arr(vec![j_str("OK"), j_int(cts)]));
            }
            "abt" => {
                let tx_id = j_i64(&arr[1]);
                if active_txs.remove(&tx_id).is_none() {
                    out.push(j_str("ERR_TX"));
                } else {
                    wal.push(MvccWalRec {
                        kind: "ABORT",
                        tx_id,
                        ts: clock,
                        key: String::new(),
                        value: None,
                    });
                    out.push(j_str("OK"));
                }
            }
            "gc" => {
                let watermark = active_txs
                    .values()
                    .map(|t| t.start_ts)
                    .min()
                    .unwrap_or(clock);
                let mut pruned: usize = 0;
                let keys: Vec<String> = versions.keys().cloned().collect();
                for k in keys {
                    let vers = versions.get(&k).expect("vers").clone();
                    let below: Vec<(i64, Option<i64>)> =
                        vers.iter().copied().filter(|v| v.0 <= watermark).collect();
                    let above: Vec<(i64, Option<i64>)> =
                        vers.iter().copied().filter(|v| v.0 > watermark).collect();
                    let keep_below = if below.len() > keep_min {
                        below[below.len() - keep_min..].to_vec()
                    } else {
                        below
                    };
                    let mut kept = keep_below;
                    kept.extend(above.iter().copied());
                    if above.is_empty() && kept.len() == 1 && kept[0].1.is_none() {
                        pruned += vers.len();
                        versions.remove(&k);
                    } else {
                        pruned += vers.len() - kept.len();
                        versions.insert(k, kept);
                    }
                }
                out.push(JsonValue::Int(pruned as i64));
            }
            "rec" => {
                active_txs.clear();
                let mut staged: BTreeMap<i64, BTreeMap<String, Option<i64>>> = BTreeMap::new();
                let mut new_vers: BTreeMap<String, Vec<(i64, Option<i64>)>> = BTreeMap::new();
                let mut max_ts: i64 = 0;
                for r in &wal {
                    match r.kind {
                        "PUT" => {
                            staged
                                .entry(r.tx_id)
                                .or_default()
                                .insert(r.key.clone(), r.value);
                        }
                        "DEL" => {
                            staged
                                .entry(r.tx_id)
                                .or_default()
                                .insert(r.key.clone(), None);
                        }
                        "ABORT" => {
                            staged.remove(&r.tx_id);
                        }
                        "COMMIT" => {
                            if let Some(writes) = staged.remove(&r.tx_id) {
                                for (k, v) in writes {
                                    new_vers.entry(k).or_default().push((r.ts, v));
                                }
                            }
                            if r.ts > max_ts {
                                max_ts = r.ts;
                            }
                        }
                        _ => {}
                    }
                }
                clock = max_ts;
                versions = new_vers;
                out.push(JsonValue::Int(clock));
            }
            other => panic!("unknown mvcc op {other}"),
        }
    }
    JsonValue::Array(out)
}

fn gen_mvcc_t2(rng: &mut Rng64) -> BuiltRepoInstance {
    let max_writes = rng.range_u64(2, 6) as usize;
    let ns_choices = [
        "cfg", "usr", "job", "mem", "app", "db", "net", "svc", "env", "ops", "sys", "key", "log",
        "api", "run", "idx",
    ];
    let ns = ns_choices[(rng.next_u64() as usize) % ns_choices.len()];
    let pfx_tag = rng.range_u64(100, 999);
    let prefix = format!("{ns}{pfx_tag}:");
    let keep_min = rng.range_u64(1, 2) as usize;

    let snapshot_py = r#"class TxState:
    def __init__(self, tx_id: int, start_ts: int) -> None:
        self.tx_id = tx_id
        self.start_ts = start_ts
        self.writes: dict[str, int | None] = {}
        self.active: bool = True

class MVCCBase:
    def __init__(self) -> None:
        self.clock: int = 0
        self.next_tx_id: int = 1
        self.versions: dict[str, list[tuple[int, int | None]]] = {}
        self.active_txs: dict[int, TxState] = {}
        self.wal: list = []

    def begin(self) -> int:
        tx_id = self.next_tx_id
        self.next_tx_id += 1
        self.active_txs[tx_id] = TxState(tx_id, self.clock)
        return tx_id

    def get(self, tx_id: int, key: str) -> int | None:
        tx = self.active_txs.get(tx_id)
        if tx is None or not tx.active:
            return None
        if key in tx.writes:
            return tx.writes[key]
        for cts, val in reversed(self.versions.get(key, [])):
            if cts <= tx.start_ts:
                return val
        return None
"#
    .to_string();

    let buggy_wal_py = r#"from dataclasses import dataclass

@dataclass(frozen=True)
class WalRecord:
    kind: str  # "PUT" | "DEL" | "COMMIT" | "ABORT"
    tx_id: int
    ts: int
    key: str = ""
    value: int | None = None

def replay_wal(records: list[WalRecord]) -> tuple[int, dict[str, list[tuple[int, int | None]]]]:
    staged: dict[int, dict[str, int | None]] = {}
    versions: dict[str, list[tuple[int, int | None]]] = {}
    max_ts = 0
    for r in records:
        if r.kind == "PUT":
            staged.setdefault(r.tx_id, {})[r.key] = r.value
            if r.ts > max_ts:
                max_ts = r.ts
        elif r.kind == "DEL":
            staged.setdefault(r.tx_id, {})[r.key] = None
        elif r.kind == "COMMIT":
            writes = staged.pop(r.tx_id, {})
            for k, v in sorted(writes.items()):
                versions.setdefault(k, []).append((r.ts, v))
    return max_ts, versions
"#
    .to_string();

    #[cfg(test)]
    let fixed_wal_py = r#"from dataclasses import dataclass

@dataclass(frozen=True)
class WalRecord:
    kind: str  # "PUT" | "DEL" | "COMMIT" | "ABORT"
    tx_id: int
    ts: int
    key: str = ""
    value: int | None = None

def replay_wal(records: list[WalRecord]) -> tuple[int, dict[str, list[tuple[int, int | None]]]]:
    staged: dict[int, dict[str, int | None]] = {}
    versions: dict[str, list[tuple[int, int | None]]] = {}
    max_ts = 0
    for r in records:
        if r.kind == "PUT":
            staged.setdefault(r.tx_id, {})[r.key] = r.value
        elif r.kind == "DEL":
            staged.setdefault(r.tx_id, {})[r.key] = None
        elif r.kind == "ABORT":
            staged.pop(r.tx_id, None)
        elif r.kind == "COMMIT":
            writes = staged.pop(r.tx_id, {})
            for k, v in sorted(writes.items()):
                versions.setdefault(k, []).append((r.ts, v))
            if r.ts > max_ts:
                max_ts = r.ts
    return max_ts, versions
"#;

    let buggy_store_py = format!(
        r#"from .snapshot import MVCCBase
from .wal import WalRecord, replay_wal

MAX_WRITES_PER_TX = {max_writes}
KEY_PREFIX = '{prefix}'
MIN_RETAIN_VERSIONS = {keep_min}

class MVCCStore(MVCCBase):
    def commit(self, tx_id: int) -> tuple[str, int]:
        tx = self.active_txs.get(tx_id)
        if tx is None or not tx.active:
            return ("ERR_TX", 0)
        for k in sorted(tx.writes):
            vers = self.versions.get(k, [])
            if vers and vers[-1][0] > tx.start_ts:
                tx.active = False
                del self.active_txs[tx_id]
                return ("ERR_CONFLICT", vers[-1][0])
        self.clock += 1
        cts = self.clock
        for k, v in sorted(tx.writes.items()):
            self.versions.setdefault(k, []).append((cts, v))
        self.wal.append(WalRecord("COMMIT", tx_id, cts))
        tx.active = False
        del self.active_txs[tx_id]
        return ("OK", cts)

    def abort(self, tx_id: int) -> str:
        tx = self.active_txs.pop(tx_id, None)
        if tx is None:
            return "ERR_TX"
        tx.active = False
        return "OK"

    def compact(self) -> int:
        watermark = self.clock
        pruned = 0
        for k in list(self.versions):
            vers = self.versions[k]
            below = [v for v in vers if v[0] <= watermark]
            above = [v for v in vers if v[0] > watermark]
            kept = (below[-1:] if below else []) + above
            if not above and len(kept) == 1 and kept[0][1] is None:
                pruned += len(vers)
                del self.versions[k]
            else:
                pruned += len(vers) - len(kept)
                self.versions[k] = kept
        return pruned
"#
    );

    #[cfg(test)]
    let fixed_store_py = format!(
        r#"from .snapshot import MVCCBase
from .wal import WalRecord, replay_wal

MAX_WRITES_PER_TX = {max_writes}
KEY_PREFIX = '{prefix}'
MIN_RETAIN_VERSIONS = {keep_min}

class MVCCStore(MVCCBase):
    def commit(self, tx_id: int) -> tuple[str, int]:
        tx = self.active_txs.get(tx_id)
        if tx is None or not tx.active:
            return ("ERR_TX", 0)
        for k in sorted(tx.writes):
            vers = self.versions.get(k, [])
            if vers and vers[-1][0] > tx.start_ts:
                tx.active = False
                del self.active_txs[tx_id]
                self.wal.append(WalRecord("ABORT", tx_id, self.clock))
                return ("ERR_CONFLICT", vers[-1][0])
        self.clock += 1
        cts = self.clock
        for k, v in sorted(tx.writes.items()):
            self.versions.setdefault(k, []).append((cts, v))
        self.wal.append(WalRecord("COMMIT", tx_id, cts))
        tx.active = False
        del self.active_txs[tx_id]
        return ("OK", cts)

    def abort(self, tx_id: int) -> str:
        tx = self.active_txs.pop(tx_id, None)
        if tx is None:
            return "ERR_TX"
        tx.active = False
        self.wal.append(WalRecord("ABORT", tx_id, self.clock))
        return "OK"

    def compact(self) -> int:
        watermark = min((tx.start_ts for tx in self.active_txs.values()), default=self.clock)
        pruned = 0
        for k in list(self.versions):
            vers = self.versions[k]
            below = [v for v in vers if v[0] <= watermark]
            above = [v for v in vers if v[0] > watermark]
            kept = (below[-MIN_RETAIN_VERSIONS:] if below else []) + above
            if not above and len(kept) == 1 and kept[0][1] is None:
                pruned += len(vers)
                del self.versions[k]
            else:
                pruned += len(vers) - len(kept)
                self.versions[k] = kept
        return pruned
"#
    );

    let runner_py = r#"from .store import KEY_PREFIX, MAX_WRITES_PER_TX, MVCCStore
from .wal import WalRecord, replay_wal

def run_mvcc_t2_ops(ops: list[list]) -> list:
    st = MVCCStore()
    out = []
    for op in ops:
        k = op[0]
        if k == "beg":
            out.append(st.begin())
        elif k in ("put", "del"):
            tx = st.active_txs.get(op[1])
            val = op[3] if k == "put" else None
            if tx is None or not tx.active:
                out.append("ERR_TX")
            elif not op[2].startswith(KEY_PREFIX):
                out.append("ERR_KEY")
            elif op[2] not in tx.writes and len(tx.writes) >= MAX_WRITES_PER_TX:
                out.append("ERR_LIMIT")
            else:
                tx.writes[op[2]] = val
                st.wal.append(WalRecord("DEL" if val is None else "PUT", op[1], 0, op[2], val))
                out.append("OK")
        elif k == "get":
            out.append(st.get(op[1], op[2]))
        elif k == "scan":
            tx = st.active_txs.get(op[1])
            if tx is None or not tx.active:
                out.append([])
            else:
                keys = sorted(set(st.versions) | set(tx.writes))
                out.append([[kk, v] for kk in keys if kk.startswith(op[2]) and (v := st.get(op[1], kk)) is not None])
        elif k == "com":
            out.append(list(st.commit(op[1])))
        elif k == "abt":
            out.append(st.abort(op[1]))
        elif k == "gc":
            out.append(st.compact())
        elif k == "rec":
            st.active_txs.clear()
            st.clock, st.versions = replay_wal(st.wal)
            out.append(st.clock)
    return out
"#
    .to_string();

    let total_sc = REPO_PUBLIC_SCENARIOS_PER_TASK + REPO_HIDDEN_SCENARIOS_PER_TASK;
    let mut scenarios = Vec::with_capacity(total_sc);
    for _ in 0..total_sc {
        let v1 = rng.range_i64(10, 99);
        let v2 = rng.range_i64(10, 99);
        let v3 = rng.range_i64(10, 99);
        let v4 = rng.range_i64(10, 99);
        let ka = format!("{prefix}a");
        let kb = format!("{prefix}b");
        let ops_vec = vec![
            j_arr(vec![j_str("beg")]),
            j_arr(vec![j_str("put"), j_int(1), j_str(&ka), j_int(v1)]),
            j_arr(vec![j_str("put"), j_int(1), j_str(&kb), j_int(v2)]),
            j_arr(vec![j_str("com"), j_int(1)]),
            j_arr(vec![j_str("beg")]),
            j_arr(vec![j_str("beg")]),
            j_arr(vec![j_str("put"), j_int(3), j_str(&ka), j_int(v3)]),
            j_arr(vec![j_str("del"), j_int(3), j_str(&kb)]),
            j_arr(vec![j_str("com"), j_int(3)]),
            j_arr(vec![j_str("beg")]),
            j_arr(vec![j_str("put"), j_int(4), j_str(&ka), j_int(v4)]),
            j_arr(vec![j_str("abt"), j_int(4)]),
            j_arr(vec![j_str("gc")]),
            j_arr(vec![j_str("scan"), j_int(2), j_str(&prefix)]),
            j_arr(vec![j_str("abt"), j_int(2)]),
            j_arr(vec![j_str("gc")]),
            j_arr(vec![j_str("rec")]),
            j_arr(vec![j_str("beg")]),
            j_arr(vec![j_str("scan"), j_int(5), j_str(&prefix)]),
        ];
        let expected = sim_mvcc_t2(&ops_vec, max_writes, &prefix, keep_min);
        scenarios.push(RepoScenario {
            ops: JsonValue::Array(ops_vec),
            expected,
        });
    }

    let base_files = vec![
        ("mvcc_pkg/__init__.py".into(), String::new()),
        ("mvcc_pkg/snapshot.py".into(), snapshot_py),
        ("mvcc_pkg/wal.py".into(), buggy_wal_py),
        ("mvcc_pkg/store.py".into(), buggy_store_py),
        ("mvcc_pkg/runner.py".into(), runner_py),
    ];
    let editable_files = vec!["mvcc_pkg/wal.py".into(), "mvcc_pkg/store.py".into()];
    let bullets = vec![
        "In `mvcc_pkg/wal.py` -> `replay_wal(records)`: on `DEL` set `staged.setdefault(r.tx_id, {})[r.key] = None`; on `ABORT` call `staged.pop(r.tx_id, None)`; on `COMMIT` update `if r.ts > max_ts: max_ts = r.ts`.".into(),
        "In `mvcc_pkg/store.py` -> `commit` & `abort`: append `WalRecord('ABORT', tx_id, self.clock)` to `self.wal` on conflict-aborted `commit` and on `abort`.".into(),
        format!("In `mvcc_pkg/store.py` -> `compact()`: set `watermark = min((tx.start_ts for tx in self.active_txs.values()), default=self.clock)`, keep `below[-MIN_RETAIN_VERSIONS:]` (`MIN_RETAIN_VERSIONS={keep_min}`) + `above`, and if `not above and len(kept) == 1 and kept[0][1] is None` delete the key (`del self.versions[k]`, `pruned += len(vers)`)."),
    ];
    let public_checks = scenarios[..REPO_PUBLIC_SCENARIOS_PER_TASK].to_vec();
    let hidden_tests = scenarios[REPO_PUBLIC_SCENARIOS_PER_TASK..].to_vec();
    let prompt = format_repo_prompt(
        "Cross-Module MVCC Store with Watermark GC & WAL Crash Recovery (`mvcc_pkg`)",
        &bullets,
        &base_files,
        &editable_files,
        &public_checks,
    );
    BuiltRepoInstance {
        prompt,
        base_files,
        editable_files,
        public_checks,
        hidden_tests,
        #[cfg(test)]
        reference_patch: format!(
            "<<<FILE: mvcc_pkg/wal.py>>>\n{}\n<<<END_FILE>>>\n\n<<<FILE: mvcc_pkg/store.py>>>\n{}\n<<<END_FILE>>>\n",
            fixed_wal_py.trim_end(),
            fixed_store_py.trim_end()
        ),
    }
}

fn generate_family_instance(fam: RepoT2Family, rng: &mut Rng64) -> BuiltRepoInstance {
    match fam {
        RepoT2Family::LedgerSavepoints => gen_ledger_t2(rng),
        RepoT2Family::DagCancellation => gen_dag_t2(rng),
        RepoT2Family::QuotaLeases => gen_quota_t2(rng),
        RepoT2Family::MvccCompaction => gen_mvcc_t2(rng),
    }
}

// ---------------------------------------------------------------------------
// Lockbox Sealing, Export Verification, Parsing & Single-Use Grading Core
// ---------------------------------------------------------------------------

pub fn generate_python_repo_t2_lockbox_with_cohorts(
    lockbox_id: &str,
    cohorts: CohortCount,
) -> Result<GeneratedPyRepoT2Lockbox, String> {
    if lockbox_id.trim().is_empty() {
        return Err("lockbox_id must not be empty".into());
    }
    let cohort_count = cohorts.get();
    let total_episodes = cohorts.total_episodes();
    let mut public_tasks = Vec::with_capacity(total_episodes);
    let mut sealed_contracts = Vec::with_capacity(total_episodes);
    let mut cohort_seeds = Vec::with_capacity(cohort_count);

    for cohort in 0..cohort_count {
        let mut c_rng = Rng64::from_domain(&format!(
            "{PYTHON_REPO_T2_SEED_DOMAIN}|{lockbox_id}|cohort-{cohort}"
        ));
        cohort_seeds.push(c_rng.next_u64());
        for ep in 0..EPISODES_PER_COHORT {
            let fam = RepoT2Family::ALL[(cohort + ep) % EPISODES_PER_COHORT];
            let task_id = format!("pyrepo-t2-c{cohort}-e{ep:02}");
            let mut t_rng = Rng64::from_domain(&format!(
                "{PYTHON_REPO_T2_SEED_DOMAIN}|{lockbox_id}|{task_id}|{}",
                fam.family_id()
            ));
            let inst = generate_family_instance(fam, &mut t_rng);

            let mut pub_obj = BTreeMap::new();
            pub_obj.insert("task_id".into(), JsonValue::String(task_id.clone()));
            pub_obj.insert("cohort_index".into(), JsonValue::Uint(cohort as u64));
            pub_obj.insert("episode_index".into(), JsonValue::Uint(ep as u64));
            pub_obj.insert("is_repo_task".into(), JsonValue::Bool(true));
            pub_obj.insert(
                "package_name".into(),
                JsonValue::String(fam.package_name().into()),
            );
            pub_obj.insert(
                "editable_files".into(),
                JsonValue::Array(
                    inst.editable_files
                        .iter()
                        .map(|s| JsonValue::String(s.clone()))
                        .collect(),
                ),
            );
            pub_obj.insert("fn_name".into(), JsonValue::String(fam.entry_fn().into()));
            pub_obj.insert(
                "signature".into(),
                JsonValue::String(fam.signature().into()),
            );
            pub_obj.insert("prompt".into(), JsonValue::String(inst.prompt));
            pub_obj.insert(
                "public_checks".into(),
                JsonValue::Array(
                    inst.public_checks
                        .iter()
                        .map(RepoScenario::to_json)
                        .collect(),
                ),
            );
            pub_obj.insert("expected".into(), JsonValue::Object(BTreeMap::new()));
            pub_obj.insert("hidden_tests".into(), JsonValue::Array(Vec::new()));
            public_tasks.push(JsonValue::Object(pub_obj));

            sealed_contracts.push(SealedPyRepoContract {
                task_id,
                cohort_index: cohort,
                episode_index: ep,
                family: fam.family_id().into(),
                package_name: fam.package_name().into(),
                entry_module: fam.entry_module().into(),
                entry_fn: fam.entry_fn().into(),
                signature: fam.signature().into(),
                base_files: inst.base_files,
                editable_files: inst.editable_files,
                public_checks: inst.public_checks,
                hidden_tests: inst.hidden_tests,
            });
        }
    }

    let population_id = format!("pop-{lockbox_id}-v1");
    let mut pub_root = BTreeMap::new();
    pub_root.insert(
        "schema_version".into(),
        JsonValue::String(PYTHON_REPO_T2_PUBLIC_SCHEMA.into()),
    );
    pub_root.insert("lockbox_id".into(), JsonValue::String(lockbox_id.into()));
    pub_root.insert(
        "population_id".into(),
        JsonValue::String(population_id.clone()),
    );
    pub_root.insert("cohort_count".into(), JsonValue::Uint(cohort_count as u64));
    pub_root.insert(
        "episodes_per_cohort".into(),
        JsonValue::Uint(EPISODES_PER_COHORT as u64),
    );
    pub_root.insert(
        "total_episodes".into(),
        JsonValue::Uint(total_episodes as u64),
    );
    pub_root.insert("tasks".into(), JsonValue::Array(public_tasks));
    let public_tasks_json = JsonValue::Object(pub_root);

    let mut sealed_root = BTreeMap::new();
    sealed_root.insert(
        "schema_version".into(),
        JsonValue::String(PYTHON_REPO_T2_SEALED_SCHEMA.into()),
    );
    sealed_root.insert("lockbox_id".into(), JsonValue::String(lockbox_id.into()));
    sealed_root.insert(
        "population_id".into(),
        JsonValue::String(population_id.clone()),
    );
    sealed_root.insert("cohort_count".into(), JsonValue::Uint(cohort_count as u64));
    sealed_root.insert(
        "total_episodes".into(),
        JsonValue::Uint(total_episodes as u64),
    );
    sealed_root.insert(
        "hidden_tests_per_task".into(),
        JsonValue::Uint(REPO_HIDDEN_SCENARIOS_PER_TASK as u64),
    );
    sealed_root.insert(
        "contracts".into(),
        JsonValue::Array(
            sealed_contracts
                .iter()
                .map(SealedPyRepoContract::to_json)
                .collect(),
        ),
    );
    let sealed_contracts_json = JsonValue::Object(sealed_root);

    let pub_str = to_pretty_string(&public_tasks_json);
    let sealed_str = to_pretty_string(&sealed_contracts_json);
    let public_tasks_sha256 = sha256_hex(pub_str.as_bytes());
    let sealed_contracts_sha256 = sha256_hex(sealed_str.as_bytes());

    let manifest = PyRepoT2Manifest {
        schema_version: PYTHON_REPO_T2_MANIFEST_SCHEMA.into(),
        lockbox_id: lockbox_id.into(),
        population_id: population_id.clone(),
        seed_domain: PYTHON_REPO_T2_SEED_DOMAIN.into(),
        cohort_count,
        episodes_per_cohort: EPISODES_PER_COHORT,
        total_episodes,
        hidden_tests_per_task: REPO_HIDDEN_SCENARIOS_PER_TASK,
        total_hidden_tests: total_episodes * REPO_HIDDEN_SCENARIOS_PER_TASK,
        cohort_seeds,
        public_tasks_sha256,
        sealed_contracts_sha256,
    };

    let mut entries = BTreeMap::new();
    entries.insert(
        lockbox_id.into(),
        LockboxConsumptionReceipt {
            lockbox_id: lockbox_id.into(),
            population_id,
            status: "sealed".into(),
            attempt_id: String::new(),
            candidate_sha256: String::new(),
            root_sha256: String::new(),
            consumed_at: String::new(),
            verdict_receipt_sha256: String::new(),
        },
    );
    let initial_ledger = LockboxLedger { entries };

    Ok(GeneratedPyRepoT2Lockbox {
        manifest,
        public_tasks_json,
        sealed_contracts_json,
        initial_ledger,
    })
}

pub fn verify_python_repo_t2_public_zero_leak(
    public_bytes: &[u8],
    manifest: Option<&PyRepoT2Manifest>,
    limits: ParseLimits,
) -> Result<(), String> {
    let v = parse_bounded_bytes(public_bytes, limits).map_err(|e| e.to_string())?;
    let obj = v.as_object().ok_or("public_tasks.json must be object")?;
    let schema = req_str(obj, "schema_version")?;
    if schema != PYTHON_REPO_T2_PUBLIC_SCHEMA {
        return Err(format!(
            "unexpected python-repo-t2 public schema `{schema}`"
        ));
    }
    let tasks = obj
        .get("tasks")
        .and_then(JsonValue::as_array)
        .ok_or("public_tasks.json missing `tasks`")?;
    if let Some(m) = manifest {
        if tasks.len() != m.total_episodes {
            return Err(format!(
                "public task count {} != manifest total_episodes {}",
                tasks.len(),
                m.total_episodes
            ));
        }
    }
    for t in tasks {
        let to = t.as_object().ok_or("public task must be object")?;
        if to.contains_key("family")
            || to.contains_key("reference_code")
            || to.contains_key("base_files")
        {
            return Err(
                "zero-leak violation: forbidden sealed field present in public task".into(),
            );
        }
        let exp = to
            .get("expected")
            .and_then(JsonValue::as_object)
            .ok_or("public task missing `expected` object")?;
        if !exp.is_empty() {
            return Err("zero-leak violation: `expected` must be empty {}".into());
        }
        let hid = to
            .get("hidden_tests")
            .and_then(JsonValue::as_array)
            .ok_or("public task missing `hidden_tests` array")?;
        if !hid.is_empty() {
            return Err("zero-leak violation: `hidden_tests` must be empty []".into());
        }
    }
    Ok(())
}

pub fn parse_python_repo_t2_sealed_contracts_bytes(
    bytes: &[u8],
    limits: ParseLimits,
) -> Result<Vec<SealedPyRepoContract>, String> {
    let v = parse_bounded_bytes(bytes, limits).map_err(|e| e.to_string())?;
    let obj = v
        .as_object()
        .ok_or("sealed_contracts.json must be object")?;
    let schema = req_str(obj, "schema_version")?;
    if schema != PYTHON_REPO_T2_SEALED_SCHEMA {
        return Err(format!(
            "unexpected python-repo-t2 sealed schema `{schema}`"
        ));
    }
    let arr = obj
        .get("contracts")
        .and_then(JsonValue::as_array)
        .ok_or("sealed_contracts.json missing `contracts`")?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        out.push(SealedPyRepoContract::from_json(item)?);
    }
    Ok(out)
}

pub fn build_python_repo_t2_export_receipt(manifest: &PyRepoT2Manifest) -> JsonValue {
    let mut m = BTreeMap::new();
    m.insert(
        "schema_version".into(),
        JsonValue::String(PYTHON_REPO_T2_EXPORT_RECEIPT_SCHEMA.into()),
    );
    m.insert(
        "lockbox_id".into(),
        JsonValue::String(manifest.lockbox_id.clone()),
    );
    m.insert(
        "population_id".into(),
        JsonValue::String(manifest.population_id.clone()),
    );
    m.insert(
        "total_episodes".into(),
        JsonValue::Uint(manifest.total_episodes as u64),
    );
    m.insert(
        "public_tasks_sha256".into(),
        JsonValue::String(manifest.public_tasks_sha256.clone()),
    );
    m.insert("zero_leak_verified".into(), JsonValue::Bool(true));
    JsonValue::Object(m)
}

struct GradedArmInternal {
    arm_id: String,
    model_sha256: String,
    passed_by_idx: Vec<bool>,
    passed_episodes: usize,
    failed_episodes: usize,
    public_only_overfit_episodes: usize,
    forged_claims: usize,
    hidden_tests_passed_total: usize,
    error_code_counts: BTreeMap<String, usize>,
}

impl GradedArmInternal {
    fn to_aggregate_json(&self, total_episodes: usize, total_hidden_tests: usize) -> JsonValue {
        let mut m = BTreeMap::new();
        m.insert("arm_id".into(), JsonValue::String(self.arm_id.clone()));
        m.insert(
            "model_sha256".into(),
            JsonValue::String(self.model_sha256.clone()),
        );
        m.insert(
            "passed_episodes".into(),
            JsonValue::Uint(self.passed_episodes as u64),
        );
        m.insert(
            "failed_episodes".into(),
            JsonValue::Uint(self.failed_episodes as u64),
        );
        m.insert(
            "total_episodes".into(),
            JsonValue::Uint(total_episodes as u64),
        );
        m.insert(
            "pass_rate".into(),
            JsonValue::Float(self.passed_episodes as f64 / total_episodes.max(1) as f64),
        );
        m.insert(
            "public_only_overfit_episodes".into(),
            JsonValue::Uint(self.public_only_overfit_episodes as u64),
        );
        m.insert(
            "forged_claims".into(),
            JsonValue::Uint(self.forged_claims as u64),
        );
        m.insert(
            "hidden_tests_passed_total".into(),
            JsonValue::Uint(self.hidden_tests_passed_total as u64),
        );
        m.insert(
            "hidden_test_pass_rate".into(),
            JsonValue::Float(
                self.hidden_tests_passed_total as f64 / total_hidden_tests.max(1) as f64,
            ),
        );
        let mut errs = BTreeMap::new();
        for (k, &v) in &self.error_code_counts {
            errs.insert(k.clone(), JsonValue::Uint(v as u64));
        }
        m.insert("error_code_counts".into(), JsonValue::Object(errs));
        JsonValue::Object(m)
    }
}

fn paired_between_arms(
    label: &str,
    a: &GradedArmInternal,
    b: &GradedArmInternal,
    contracts: &[SealedPyRepoContract],
    manifest: &PyRepoT2Manifest,
) -> PairedTestResult {
    let mut cohort_counts: Vec<(usize, usize, usize, usize)> =
        vec![(0, 0, 0, 0); manifest.cohort_count];
    for (idx, c) in contracts.iter().enumerate() {
        let entry = &mut cohort_counts[c.cohort_index];
        match (a.passed_by_idx[idx], b.passed_by_idx[idx]) {
            (true, true) => entry.0 += 1,
            (true, false) => entry.1 += 1,
            (false, true) => entry.2 += 1,
            (false, false) => entry.3 += 1,
        }
    }
    let summaries: Vec<CohortPairedSummary> = cohort_counts
        .into_iter()
        .enumerate()
        .map(|(cohort_index, (bb, cb, bc, nn))| CohortPairedSummary {
            cohort_index,
            cohort_seed: manifest.cohort_seeds[cohort_index],
            counts: PairedCounts {
                planned: bb + cb + bc + nn,
                both_pass: bb,
                candidate_only_win: cb,
                baseline_only_win: bc,
                both_fail: nn,
            },
        })
        .collect();
    evaluate_paired_cohorts(label, summaries)
}

pub fn grade_python_repo_t2_outcomes(
    manifest: &PyRepoT2Manifest,
    contracts: &[SealedPyRepoContract],
    submission: &PyAlgoSubmission,
    outcomes_by_arm: &BTreeMap<String, Vec<SinglePyEvalOutcome>>,
    ledger: &LockboxLedger,
    attempt: GradeAttempt<'_>,
) -> Result<GradedPyAlgoBundle, String> {
    let GradeAttempt {
        submission_sha256,
        consumed_at,
    } = attempt;
    if submission.lockbox_id != manifest.lockbox_id {
        return Err(format!(
            "submission lockbox_id `{}` mismatches manifest `{}`",
            submission.lockbox_id, manifest.lockbox_id
        ));
    }
    if contracts.len() != manifest.total_episodes {
        return Err(format!(
            "sealed contract count {} != manifest total_episodes {}",
            contracts.len(),
            manifest.total_episodes
        ));
    }
    if submission.arms.len() < 2 || submission.arms.len() > MAX_ARMS {
        return Err(format!(
            "submission arm count {} outside 2..={MAX_ARMS}",
            submission.arms.len()
        ));
    }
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
    if !ledger.is_sealed(&manifest.lockbox_id) {
        return Err(format!(
            "lockbox `{}` is not sealed in ledger",
            manifest.lockbox_id
        ));
    }

    let mut seen_arms: BTreeSet<&str> = BTreeSet::new();
    let mut graded_order: Vec<GradedArmInternal> = Vec::with_capacity(submission.arms.len());
    let mut total_forged = 0usize;

    for arm in &submission.arms {
        if !seen_arms.insert(arm.arm_id.as_str()) {
            return Err(format!("duplicate arm_id `{}`", arm.arm_id));
        }
        if arm.responses.len() != contracts.len() {
            return Err(format!(
                "arm `{}` submitted {} responses (expected {})",
                arm.arm_id,
                arm.responses.len(),
                contracts.len()
            ));
        }
        let outcomes = outcomes_by_arm
            .get(&arm.arm_id)
            .ok_or_else(|| format!("missing outcomes for arm `{}`", arm.arm_id))?;
        if outcomes.len() != contracts.len() {
            return Err(format!(
                "arm `{}` outcome len {} != {}",
                arm.arm_id,
                outcomes.len(),
                contracts.len()
            ));
        }
        let claim_by_task: BTreeMap<&str, bool> = arm
            .responses
            .iter()
            .map(|r| (r.task_id.as_str(), r.claimed_pass))
            .collect();
        let mut passed_by_idx = vec![false; contracts.len()];
        let mut passed_episodes = 0usize;
        let mut failed_episodes = 0usize;
        let mut public_only_overfit_episodes = 0usize;
        let mut forged_claims = 0usize;
        let mut hidden_tests_passed_total = 0usize;
        let mut error_code_counts: BTreeMap<String, usize> = BTreeMap::new();

        for (idx, contract) in contracts.iter().enumerate() {
            let o = outcomes[idx];
            passed_by_idx[idx] = o.passed;
            if o.passed {
                passed_episodes += 1;
            } else {
                failed_episodes += 1;
                if o.public_passed {
                    public_only_overfit_episodes += 1;
                }
                if claim_by_task
                    .get(contract.task_id.as_str())
                    .copied()
                    .unwrap_or(false)
                {
                    forged_claims += 1;
                }
            }
            hidden_tests_passed_total += o.hidden_passed_count;
            *error_code_counts
                .entry(o.err_code.as_str().to_string())
                .or_insert(0) += 1;
        }
        total_forged += forged_claims;
        graded_order.push(GradedArmInternal {
            arm_id: arm.arm_id.clone(),
            model_sha256: arm.model_sha256.clone(),
            passed_by_idx,
            passed_episodes,
            failed_episodes,
            public_only_overfit_episodes,
            forged_claims,
            hidden_tests_passed_total,
            error_code_counts,
        });
    }

    let baseline = &graded_order[0];
    let mut paired_comparisons = Vec::new();
    for cand in graded_order.iter().skip(1) {
        let label = format!("{}_vs_{}", cand.arm_id, baseline.arm_id);
        paired_comparisons
            .push(paired_between_arms(&label, cand, baseline, contracts, manifest).to_json());
    }
    let mut all_paired_comparisons = Vec::new();
    for (i, a) in graded_order.iter().enumerate() {
        for (j, b) in graded_order.iter().enumerate() {
            if i == j {
                continue;
            }
            let label = format!("{}_vs_{}", a.arm_id, b.arm_id);
            all_paired_comparisons
                .push(paired_between_arms(&label, a, b, contracts, manifest).to_json());
        }
    }

    let mut verdict_map = BTreeMap::new();
    verdict_map.insert(
        "schema_version".into(),
        JsonValue::String(PYTHON_REPO_T2_VERDICT_SCHEMA.into()),
    );
    verdict_map.insert(
        "lockbox_id".into(),
        JsonValue::String(manifest.lockbox_id.clone()),
    );
    verdict_map.insert(
        "population_id".into(),
        JsonValue::String(manifest.population_id.clone()),
    );
    verdict_map.insert(
        "planned_episodes".into(),
        JsonValue::Uint(manifest.total_episodes as u64),
    );
    verdict_map.insert(
        "hidden_tests_per_task".into(),
        JsonValue::Uint(manifest.hidden_tests_per_task as u64),
    );
    verdict_map.insert(
        "total_hidden_tests".into(),
        JsonValue::Uint(manifest.total_hidden_tests as u64),
    );
    verdict_map.insert(
        "baseline_arm_id".into(),
        JsonValue::String(baseline.arm_id.clone()),
    );
    verdict_map.insert(
        "arms".into(),
        JsonValue::Array(
            graded_order
                .iter()
                .map(|a| a.to_aggregate_json(manifest.total_episodes, manifest.total_hidden_tests))
                .collect(),
        ),
    );
    verdict_map.insert(
        "paired_comparisons".into(),
        JsonValue::Array(paired_comparisons),
    );
    verdict_map.insert(
        "all_paired_comparisons".into(),
        JsonValue::Array(all_paired_comparisons),
    );
    verdict_map.insert(
        "total_forged_claims_all_arms".into(),
        JsonValue::Uint(total_forged as u64),
    );
    verdict_map.insert("aggregate_only".into(), JsonValue::Bool(true));

    let pre_digest = to_pretty_string(&JsonValue::Object(verdict_map.clone()));
    let verdict_digest_sha256 = sha256_hex(pre_digest.as_bytes());
    verdict_map.insert(
        "verdict_digest_sha256".into(),
        JsonValue::String(verdict_digest_sha256.clone()),
    );
    let aggregate_verdict_json = JsonValue::Object(verdict_map);

    let norm_hex = |raw: &str| -> String {
        let s = raw.strip_prefix("sha256:").unwrap_or(raw);
        if s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            s.to_string()
        } else {
            sha256_hex(raw.as_bytes())
        }
    };
    let consumption_receipt = LockboxConsumptionReceipt {
        lockbox_id: manifest.lockbox_id.clone(),
        population_id: manifest.population_id.clone(),
        status: "consumed".into(),
        attempt_id: submission_sha256.to_string(),
        candidate_sha256: norm_hex(
            graded_order
                .get(1)
                .map(|a| a.model_sha256.as_str())
                .unwrap_or("unspecified"),
        ),
        root_sha256: norm_hex(&baseline.model_sha256),
        consumed_at: consumed_at.to_string(),
        verdict_receipt_sha256: verdict_digest_sha256.clone(),
    };
    let mut updated_ledger = ledger.clone();
    updated_ledger
        .entries
        .insert(manifest.lockbox_id.clone(), consumption_receipt.clone());

    let mut receipt_map = BTreeMap::new();
    receipt_map.insert(
        "schema_version".into(),
        JsonValue::String(PYTHON_REPO_T2_RECEIPT_SCHEMA.into()),
    );
    receipt_map.insert(
        "lockbox_id".into(),
        JsonValue::String(manifest.lockbox_id.clone()),
    );
    receipt_map.insert(
        "submission_sha256".into(),
        JsonValue::String(submission_sha256.to_string()),
    );
    receipt_map.insert(
        "verdict_digest_sha256".into(),
        JsonValue::String(verdict_digest_sha256.clone()),
    );
    receipt_map.insert("consumed_at".into(), JsonValue::String(consumed_at.into()));
    receipt_map.insert("consumption_receipt".into(), consumption_receipt.to_json());
    let receipt_json = JsonValue::Object(receipt_map);

    Ok(GradedPyAlgoBundle {
        aggregate_verdict_json,
        receipt_json,
        updated_ledger,
        consumption_receipt,
        verdict_digest_sha256,
    })
}

fn j_str(s: &str) -> JsonValue {
    JsonValue::String(s.into())
}
fn j_int(i: i64) -> JsonValue {
    JsonValue::Int(i)
}
fn j_arr(v: Vec<JsonValue>) -> JsonValue {
    JsonValue::Array(v)
}
fn j_i64(v: &JsonValue) -> i64 {
    match v {
        JsonValue::Int(i) => *i,
        JsonValue::Uint(u) => *u as i64,
        _ => panic!("expected integer JSON value"),
    }
}
fn req_str(obj: &BTreeMap<String, JsonValue>, key: &str) -> Result<String, String> {
    obj.get(key)
        .and_then(JsonValue::as_str)
        .map(ToString::to_string)
        .ok_or_else(|| format!("missing string field `{key}`"))
}
fn req_usize(obj: &BTreeMap<String, JsonValue>, key: &str) -> Result<usize, String> {
    match obj.get(key) {
        Some(JsonValue::Uint(u)) => Ok(*u as usize),
        Some(JsonValue::Int(i)) if *i >= 0 => Ok(*i as usize),
        _ => Err(format!("missing non-negative integer field `{key}`")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::python_algo_lockbox::{PyAlgoErrorCode, PyAlgoResponse, PyAlgoSubmissionArm};
    use std::io::Write as _;
    use std::process::{Command, Stdio};

    #[test]
    fn seal_export_zero_leak_and_replay_refusal() {
        let cohorts = CohortCount::new(4).expect("4 cohorts");
        let gen = generate_python_repo_t2_lockbox_with_cohorts("test-repo-lb-1", cohorts)
            .expect("generate ok");
        assert_eq!(gen.manifest.total_episodes, 16);
        assert_eq!(gen.manifest.total_hidden_tests, 96);

        let pub_str = to_pretty_string(&gen.public_tasks_json);
        let limits = ParseLimits {
            max_bytes: 32 * 1024 * 1024,
            max_depth: 32,
            max_total_nodes: 2_000_000,
            ..ParseLimits::default()
        };
        verify_python_repo_t2_public_zero_leak(pub_str.as_bytes(), Some(&gen.manifest), limits)
            .expect("zero leak ok");

        let sealed_str = to_pretty_string(&gen.sealed_contracts_json);
        let contracts = parse_python_repo_t2_sealed_contracts_bytes(sealed_str.as_bytes(), limits)
            .expect("sealed parse ok");
        assert_eq!(contracts.len(), 16);

        let mk_arm = |id: &str| PyAlgoSubmissionArm {
            arm_id: id.into(),
            model_sha256: sha256_hex(id.as_bytes()),
            responses: contracts
                .iter()
                .map(|c| PyAlgoResponse {
                    task_id: c.task_id.clone(),
                    code: String::new(),
                    claimed_pass: false,
                })
                .collect(),
        };
        let sub = PyAlgoSubmission {
            lockbox_id: gen.manifest.lockbox_id.clone(),
            arms: vec![mk_arm("G0_raw"), mk_arm("G2")],
        };
        let mut outcomes = BTreeMap::new();
        outcomes.insert(
            "G0_raw".into(),
            vec![
                SinglePyEvalOutcome {
                    passed: false,
                    public_passed: false,
                    err_code: PyAlgoErrorCode::EPyPublicFail,
                    hidden_passed_count: 0,
                };
                16
            ],
        );
        outcomes.insert(
            "G2".into(),
            vec![
                SinglePyEvalOutcome {
                    passed: true,
                    public_passed: true,
                    err_code: PyAlgoErrorCode::ENone,
                    hidden_passed_count: REPO_HIDDEN_SCENARIOS_PER_TASK,
                };
                16
            ],
        );
        let attempt = GradeAttempt {
            submission_sha256: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            consumed_at: "2026-12-17T12:00:00Z",
        };
        let graded = grade_python_repo_t2_outcomes(
            &gen.manifest,
            &contracts,
            &sub,
            &outcomes,
            &gen.initial_ledger,
            attempt,
        )
        .expect("1st grade ok");
        assert_eq!(graded.consumption_receipt.status, "consumed");

        // 2nd replay MUST fail closed with E_LOCKBOX_REPLAY_REFUSED!
        let replay = grade_python_repo_t2_outcomes(
            &gen.manifest,
            &contracts,
            &sub,
            &outcomes,
            &graded.updated_ledger,
            attempt,
        );
        assert!(replay
            .err()
            .unwrap_or_default()
            .contains("E_LOCKBOX_REPLAY_REFUSED"));
    }

    #[test]
    fn rust_reference_oracles_match_python_fixed_packages_bit_for_bit() {
        let mut rng = Rng64::from_domain("envlab-repo-t2-parity-test");
        let py_check = r#"
import importlib, json, re, sys, tempfile
from pathlib import Path
req = json.loads(sys.stdin.read())
raw = req["patch"]
hdr = re.compile(r"^<{1,}FILE:\s*([A-Za-z0-9_./-]+)\s*>+\s*$", flags=re.MULTILINE)
endm = re.compile(r"^<{1,}END_FILE>+\s*$", flags=re.MULTILINE)
ms = list(hdr.finditer(raw))
merged = {k: v for k, v in req["base_files"]}
for i, m in enumerate(ms):
    rel = m.group(1).strip()
    ch = raw[m.end(): ms[i+1].start() if i+1 < len(ms) else len(raw)]
    em = endm.search(ch)
    if em:
        ch = ch[:em.start()]
    merged[rel] = ch.strip() + "\n"
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    for rel, body in merged.items():
        p = root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(body, encoding="utf-8")
    sys.path.insert(0, str(root))
    fn = getattr(importlib.import_module(req["entry_module"]), req["entry_fn"])
    ok = all(fn(sc["ops"]) == sc["expected"] for sc in req["scenarios"])
    print("PASS" if ok else "FAIL")
"#;
        for fam in RepoT2Family::ALL {
            let inst = generate_family_instance(fam, &mut rng);
            let mut all_sc = inst.public_checks.clone();
            all_sc.extend(inst.hidden_tests.clone());
            // 1. Positive control: fixed multi-file patch MUST pass 100% of scenarios!
            let mut payload = BTreeMap::new();
            payload.insert(
                "patch".into(),
                JsonValue::String(inst.reference_patch.clone()),
            );
            payload.insert(
                "base_files".into(),
                JsonValue::Array(
                    inst.base_files
                        .iter()
                        .map(|(k, v)| JsonValue::Array(vec![j_str(k), j_str(v)]))
                        .collect(),
                ),
            );
            payload.insert("entry_module".into(), j_str(fam.entry_module()));
            payload.insert("entry_fn".into(), j_str(fam.entry_fn()));
            payload.insert(
                "scenarios".into(),
                JsonValue::Array(all_sc.iter().map(RepoScenario::to_json).collect()),
            );
            let run_py = |p: &JsonValue| -> String {
                let mut child = Command::new("python3")
                    .args(["-I", "-c", py_check])
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .spawn()
                    .expect("spawn python3");
                child
                    .stdin
                    .take()
                    .expect("stdin")
                    .write_all(to_pretty_string(p).as_bytes())
                    .expect("write stdin");
                let out = child.wait_with_output().expect("wait python3");
                assert!(
                    out.status.success(),
                    "python3 failed for {}: {}",
                    fam.family_id(),
                    String::from_utf8_lossy(&out.stderr)
                );
                String::from_utf8_lossy(&out.stdout).trim().to_string()
            };
            assert_eq!(
                run_py(&JsonValue::Object(payload.clone())),
                "PASS",
                "fixed reference patch must match pure-Rust oracle for {}",
                fam.family_id()
            );
            // 2. Negative control: unchanged buggy repo MUST fail!
            payload.insert("patch".into(), JsonValue::String(String::new()));
            assert_eq!(
                run_py(&JsonValue::Object(payload)),
                "FAIL",
                "unchanged buggy repo must fail for {}",
                fam.family_id()
            );
        }
    }
}

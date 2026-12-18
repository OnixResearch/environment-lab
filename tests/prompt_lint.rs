use environment_lab::json::{parse_bounded_bytes, ParseLimits};
use environment_lab::prompt_lint::{lint_lockbox_pack, PromptLintCode, PROMPT_LINT_REPORT_SCHEMA};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "envlab-prompt-lint-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn repo_path(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)
}

fn lint_population(rel: &str) -> environment_lab::prompt_lint::LockboxPromptLintReport {
    let bytes = fs::read(repo_path(rel).join("public_tasks.json")).unwrap();
    let limits = ParseLimits {
        max_bytes: 32 * 1024 * 1024,
        max_depth: 32,
        max_total_nodes: 2_000_000,
        ..ParseLimits::default()
    };
    lint_lockbox_pack(&bytes, limits).unwrap()
}

#[test]
fn v4_v5_v6_and_v7_lockboxes_pass_100_percent_clean() {
    for rel in [
        "populations/envlab-zero-chk-sym-lockbox-v4",
        "populations/envlab-zero-chk-sym-lockbox-v5",
        "populations/envlab-zero-chk-sym-lockbox-v6",
        "populations/envlab-zero-chk-sym-lockbox-v7",
    ] {
        let report = lint_population(rel);
        assert_eq!(report.schema_version, PROMPT_LINT_REPORT_SCHEMA);
        assert_eq!(report.total_tasks, 32, "{rel}");
        assert!(
            report.passed,
            "{rel} should pass 100% clean, got findings: {:?}",
            report.findings_by_code
        );
        assert_eq!(report.clean_tasks, 32, "{rel}");
        assert_eq!(report.flagged_tasks, 0, "{rel}");
        assert_eq!(report.total_findings, 0, "{rel}");
        assert!(report
            .tasks
            .iter()
            .all(|t| t.clean && t.block_headers_checked >= 3));
    }
}

#[test]
fn v3_flags_flat_thermal_storage_dispatch_and_passes_indented_orbital_power_bus() {
    let v3_dir = repo_path("populations/envlab-zero-chk-sym-lockbox-v3");
    let raw_bytes = fs::read(v3_dir.join("public_tasks.json")).unwrap();
    let limits = ParseLimits {
        max_bytes: 32 * 1024 * 1024,
        max_depth: 32,
        max_total_nodes: 2_000_000,
        ..ParseLimits::default()
    };
    let report = lint_lockbox_pack(&raw_bytes, limits).unwrap();
    assert!(!report.passed);
    assert_eq!(report.total_tasks, 32);
    assert_eq!(report.clean_tasks, 8);
    assert_eq!(report.flagged_tasks, 24);

    // Cross-check family-by-family from public_tasks.json prompt headers (zero sealed peeking).
    let parsed = parse_bounded_bytes(&raw_bytes, limits).unwrap();
    let tasks_json = parsed.req_field("tasks").unwrap().as_array().unwrap();
    let mut thermal_checked = 0usize;
    let mut orbital_checked = 0usize;

    for (task_val, lint_res) in tasks_json.iter().zip(report.tasks.iter()) {
        let prompt = task_val.req_field("prompt").unwrap().as_str().unwrap();
        if prompt.contains("thermal storage dispatch") {
            thermal_checked += 1;
            assert!(
                !lint_res.clean,
                "thermal storage dispatch task `{}` must be flagged",
                lint_res.task_id
            );
            assert!(
                lint_res.has_code(PromptLintCode::UnindentedBlockBody),
                "expected UnindentedBlockBody on `{}`",
                lint_res.task_id
            );
            assert!(
                lint_res.has_code(PromptLintCode::FlatNestedControlFlow),
                "expected FlatNestedControlFlow on `{}`",
                lint_res.task_id
            );
            assert!(
                lint_res.has_code(PromptLintCode::AmbiguousTrailingClause),
                "expected AmbiguousTrailingClause on `{}`",
                lint_res.task_id
            );
        } else if prompt.contains("orbital power bus dispatch") {
            orbital_checked += 1;
            assert!(
                lint_res.clean,
                "properly indented orbital power bus task `{}` must pass clean, got {:?}",
                lint_res.task_id, lint_res.findings
            );
            assert_eq!(lint_res.max_nesting_indent, 4);
        } else {
            assert!(
                !lint_res.clean,
                "flat v3 task `{}` must be flagged",
                lint_res.task_id
            );
            assert!(lint_res.has_code(PromptLintCode::UnindentedBlockBody));
        }
    }

    assert_eq!(thermal_checked, 8);
    assert_eq!(orbital_checked, 8);
}

#[test]
fn tts_gen5_lockbox_passes_clean() {
    let report = lint_population("populations/envlab-tts-gen5-lockbox-v1");
    assert!(report.passed);
    assert_eq!(report.total_tasks, 64);
    assert_eq!(report.clean_tasks, 64);
    assert_eq!(report.flagged_tasks, 0);
}

#[test]
fn cli_lint_prompts_handles_clean_and_flagged_populations_and_out_dir() {
    let bin = env!("CARGO_BIN_EXE_environment-lab");

    // 1. Clean v5 run -> exit code 0, valid JSON on stdout, zero host paths.
    let v5_out = Command::new(bin)
        .args(["lint-prompts", "--population"])
        .arg(repo_path("populations/envlab-zero-chk-sym-lockbox-v5"))
        .output()
        .unwrap();
    assert!(
        v5_out.status.success(),
        "v5 lint-prompts should exit 0, stderr: {}",
        String::from_utf8_lossy(&v5_out.stderr)
    );
    let stdout_str = String::from_utf8(v5_out.stdout).unwrap();
    for forbidden in ["/home/", "/Users/", "/tmp/", "192.168.", "127.0.0.1"] {
        assert!(
            !stdout_str.contains(forbidden),
            "stdout leaked forbidden token `{forbidden}`"
        );
    }
    let v5_json = parse_bounded_bytes(stdout_str.as_bytes(), ParseLimits::default()).unwrap();
    assert_eq!(v5_json.req_field("passed").unwrap().as_bool(), Some(true));
    assert_eq!(v5_json.req_field("clean_tasks").unwrap().as_u64(), Some(32));
    assert_eq!(
        v5_json.req_field("flagged_tasks").unwrap().as_u64(),
        Some(0)
    );

    // 2. Flagged v3 run with --out -> exit code 1, complete publication artifacts.
    let tmp = TempDir::new();
    let out_dir = tmp.0.join("v3-lint");
    let v3_out = Command::new(bin)
        .args(["lint-prompts", "--population"])
        .arg(repo_path("populations/envlab-zero-chk-sym-lockbox-v3"))
        .args(["--out"])
        .arg(&out_dir)
        .output()
        .unwrap();
    assert_eq!(
        v3_out.status.code(),
        Some(1),
        "v3 lint-prompts should exit 1 when flagged"
    );
    assert!(out_dir.join("COMPLETE").exists());
    assert_eq!(fs::metadata(out_dir.join("COMPLETE")).unwrap().len(), 0);
    let report_bytes = fs::read(out_dir.join("prompt_lint_report.json")).unwrap();
    let report_json = parse_bounded_bytes(&report_bytes, ParseLimits::default()).unwrap();
    assert_eq!(
        report_json.req_field("passed").unwrap().as_bool(),
        Some(false)
    );
    assert_eq!(
        report_json.req_field("clean_tasks").unwrap().as_u64(),
        Some(8)
    );
    assert_eq!(
        report_json.req_field("flagged_tasks").unwrap().as_u64(),
        Some(24)
    );
    let summary = fs::read_to_string(out_dir.join("summary.md")).unwrap();
    assert!(summary.contains("FLAGGED"));
    assert!(summary.contains("flat_nested_control_flow"));
}

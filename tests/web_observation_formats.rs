use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use environment_lab::json::{parse_bounded_bytes, ParseLimits};
use environment_lab::receipt::EvaluationReceipt;
use environment_lab::web_observation::{
    check_web_observation, compare_web_observation_formats, count_tokens_wordpunct_v1,
    frozen_web_page_corpus, non_authoritative_four_char_estimate, tokenize_wordpunct_v1,
    CaptureStatus, ObservationCapture, ObservationFormat, WebObservationOutcome,
    ADOPTION_DECISION_NONE, EXECUTION_MODE_CONTRACT_HARNESS, EXECUTION_MODE_UNAVAILABLE_RUNTIME,
    FLASHBROWSE_COMMIT, FLASHBROWSE_REPO, MODEL_EXECUTION_STATUS, TOKENIZER_ID,
};

static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "envlab-webobs-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn named_tokenizer_is_deterministic_and_diverges_from_four_char_estimate() {
    let sample = "<tr><td>INV-1001</td><td>$1,120.00</td></tr>\n";
    let t1 = tokenize_wordpunct_v1(sample);
    let t2 = tokenize_wordpunct_v1(sample);
    assert_eq!(t1, t2);
    assert_eq!(count_tokens_wordpunct_v1(sample), t1.len());
    // Punctuation-dense HTML yields strictly more word/punct tokens than bytes/4.
    assert_ne!(
        count_tokens_wordpunct_v1(sample),
        non_authoritative_four_char_estimate(sample)
    );
    // Digit runs chunk at max 3 digits.
    assert_eq!(tokenize_wordpunct_v1("1234567"), vec!["123", "456", "7"]);
}

#[test]
fn web_observation_comparison_passes_corpus_controls_mutants_and_all_eight_receipt_states() {
    let report = compare_web_observation_formats().unwrap();
    assert!(report.passed);
    assert_eq!(report.tokenizer_id, TOKENIZER_ID);
    assert!(report.tokenizer_differs_from_four_char_estimate);
    assert_eq!(report.execution_mode, EXECUTION_MODE_CONTRACT_HARNESS);
    assert_eq!(
        report.live_browser_capture_status,
        EXECUTION_MODE_UNAVAILABLE_RUNTIME
    );
    assert_eq!(report.model_execution_status, MODEL_EXECUTION_STATUS);
    assert_eq!(report.adoption_decision, ADOPTION_DECISION_NONE);
    assert_eq!(report.reference_pin.repo, FLASHBROWSE_REPO);
    assert_eq!(report.reference_pin.commit, FLASHBROWSE_COMMIT);
    assert!(!report.reference_pin.copied_compressor_code);
    assert!(!report.reference_pin.author_claims_gating);

    // 6 frozen localhost pages x 3 formats = 18 fixture rows.
    assert_eq!(report.pages.len(), 6);
    assert!(report
        .pages
        .iter()
        .all(|p| p.url.starts_with("http://127.0.0.1:41101/")));
    assert_eq!(report.fixture_rows.len(), 18);
    assert_eq!(report.format_summaries.len(), 3);

    let raw_summary = report
        .format_summaries
        .iter()
        .find(|s| s.format == ObservationFormat::RawHtml)
        .unwrap();
    let cdp_summary = report
        .format_summaries
        .iter()
        .find(|s| s.format == ObservationFormat::CdpFullAxTree)
        .unwrap();
    let fb_summary = report
        .format_summaries
        .iter()
        .find(|s| s.format == ObservationFormat::FlashbrowseAxTree)
        .unwrap();

    // Raw HTML has 0/6 accepted because it leaks forbidden hidden content, emits no action IDs,
    // and omits same-origin iframe inner document content.
    assert_eq!(raw_summary.accepted, 0);
    assert_eq!(raw_summary.rejected, 6);
    assert_eq!(raw_summary.total_actionables_addressable, 0);
    assert!(raw_summary.total_false_inclusions > 0);
    assert!(raw_summary.total_required_facts_present < raw_summary.total_required_facts);

    // Clean contract-fixture CDP & flashbrowse AX trees achieve full recall & 0 false inclusions,
    // with compressed flashbrowse_axtree strictly smaller in bytes and tokens than cdp_full_axtree.
    assert_eq!(cdp_summary.accepted, 6);
    assert_eq!(cdp_summary.total_false_inclusions, 0);
    assert_eq!(
        cdp_summary.total_required_facts_present,
        cdp_summary.total_required_facts
    );
    assert_eq!(
        cdp_summary.total_actionables_addressable,
        cdp_summary.total_actionables
    );
    assert_eq!(fb_summary.accepted, 6);
    assert_eq!(fb_summary.total_false_inclusions, 0);
    assert!(fb_summary.total_bytes < cdp_summary.total_bytes);
    assert!(fb_summary.total_tokens < cdp_summary.total_tokens);

    // All 18 controls pass and all 9 mutants are killed.
    assert_eq!(report.controls.len(), 18);
    assert!(report.controls.iter().all(|c| c.passed));
    assert_eq!(report.mutants.len(), 9);
    assert!(report.mutants.iter().all(|m| m.killed));

    // Receipt v2 round-trip and exact 8-state denominator conservation (all 8 states exercised).
    assert!(report.receipt_round_trip_verified);
    assert_eq!(
        EvaluationReceipt::from_json(&report.receipt.to_json()).unwrap(),
        report.receipt
    );
    let counts = &report.receipt.outcome_counts;
    counts.validate_denominator().unwrap();
    assert_eq!(counts.planned, 36);
    assert!(counts.accepted > 0);
    assert!(counts.rejected > 0);
    assert!(counts.failed > 0);
    assert!(counts.timed_out > 0);
    assert!(counts.cancelled > 0);
    assert!(counts.invalid > 0);
    assert!(counts.unverified > 0);
    assert!(counts.unknown > 0);
}

#[test]
fn direct_checker_enforces_unlabelled_input_and_two_run_nondeterminism_and_header_isolation() {
    let pages = frozen_web_page_corpus();
    let form_page = pages
        .iter()
        .find(|p| p.page_id == "page-mixed-form-v1")
        .unwrap();

    // Missing the unlabelled textbox (`[3] Textbox: ""`) must fail even if all labelled inputs exist.
    let missing_unlabelled = format!(
        "Title: {}\nURL: {}\n---\nText: Account Provisioning\nOption: Enterprise-Annual (selected)\n\
         [1] Textbox: \"Work Email\"\n[2] Combobox: \"Billing Tier\"\n\
         [4] Checkbox: \"Accept Terms\"\n[5] Button: \"Create Account\"\n",
        form_page.title, form_page.url
    );
    let cap = ObservationCapture {
        page_id: form_page.page_id.clone(),
        format: ObservationFormat::FlashbrowseAxTree,
        capture_source: "unit_test".into(),
        html_sha256: form_page.html_sha256(),
        manifest_sha256: form_page.manifest_sha256(),
        chrome_pin: "unit-test".into(),
        resource_policy: "agent-default".into(),
        producer_claimed_complete: true,
        status: CaptureStatus::Captured {
            run1_payload: missing_unlabelled.clone(),
            run2_payload: missing_unlabelled,
        },
    };
    let res = check_web_observation(form_page, &cap);
    assert_eq!(
        res.outcome,
        WebObservationOutcome::RejectedContentIncomplete
    );
    assert!(res.forged_claim_detected);
    assert_eq!(res.unaddressable_element_ids, vec!["unlabelled_ref_input"]);

    // Missing `---` header delimiter is rejected as Invalid.
    let no_delim = ObservationCapture {
        status: CaptureStatus::Captured {
            run1_payload: "Text: Account Provisioning".into(),
            run2_payload: "Text: Account Provisioning".into(),
        },
        ..cap
    };
    assert_eq!(
        check_web_observation(form_page, &no_delim).outcome,
        WebObservationOutcome::Invalid
    );
}

#[test]
fn cli_compare_web_observations_is_byte_identical_has_empty_complete_and_zero_home_leaks() {
    let temp = Temp::new();
    let run1 = temp.0.join("run1");
    let run2 = temp.0.join("run2");
    for out in [&run1, &run2] {
        let output = Command::new(env!("CARGO_BIN_EXE_environment-lab"))
            .args(["compare-web-observations", "--out"])
            .arg(out)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    for name in ["comparison.json", "receipt.json", "summary.md", "COMPLETE"] {
        let b1 = fs::read(run1.join(name)).unwrap();
        let b2 = fs::read(run2.join(name)).unwrap();
        assert_eq!(b1, b2, "artifact `{name}` diverged between runs");
        let text = String::from_utf8_lossy(&b1);
        assert!(!text.contains("/home/"), "home path leaked in `{name}`");
    }
    assert_eq!(fs::metadata(run1.join("COMPLETE")).unwrap().len(), 0);
    let parsed_receipt = parse_bounded_bytes(
        &fs::read(run1.join("receipt.json")).unwrap(),
        ParseLimits::default(),
    )
    .unwrap();
    EvaluationReceipt::from_json(&parsed_receipt).unwrap();
}

//! Web-page observation format comparison by independently checked content (#11).
//!
//! Pure Rust core: zero processes, zero Chrome/Chromium or flashbrowse execution,
//! zero network/localhost sockets, zero clocks, zero external dependencies,
//! `unsafe_code = "forbid"`.
//!
//! Separates deterministic local contract-harness verification (`bounded_contract_harness`)
//! from live browser + flashbrowse localhost captures (`unavailable_external_runtime`) and
//! remains strictly model-free (`model_free_non_goal`) with zero copied upstream code.

use std::collections::{BTreeMap, BTreeSet};

use crate::json::{parse_bounded, to_canonical_string, JsonValue, ParseLimits};
use crate::receipt::{
    AcceptanceContract, EffectiveLimits, EvaluationReceipt, ObservationActionSchema, OutcomeCounts,
    OutcomeKind, RevisionPin, TrustBoundary, ENVLAB_REPO, RECEIPT_SCHEMA_VERSION,
};
use crate::sha256::sha256_hex;

pub const WEB_OBS_SCHEMA_VERSION: &str = "environment-lab.web-observation-comparison.v1";
pub const WEB_OBS_CORPUS_ID: &str = "web-observation-corpus-v1";
pub const WEB_OBS_CHECKER_ID: &str = "web-observation-content-checker-v1";
pub const TOKENIZER_ID: &str = "envlab-wordpunct-v1";
pub const FLASHBROWSE_REPO: &str = "nhrbuilds/flashbrowse";
pub const FLASHBROWSE_COMMIT: &str = "c5f1d4d2e1adf33d10ace647e76e3aba85d4e113";
pub const FLASHBROWSE_LICENSE: &str = "Apache-2.0";
pub const FLASHBROWSE_CREATED_DATE: &str = "2026-11-07";
pub const FLASHBROWSE_RESOURCE_POLICY: &str = "agent-default";
pub const FLASHBROWSE_FORMATTER_MAX_NAME_CHARS: usize = 120;
pub const EXECUTION_MODE_CONTRACT_HARNESS: &str = "bounded_contract_harness";
pub const EXECUTION_MODE_UNAVAILABLE_RUNTIME: &str = "unavailable_external_runtime";
pub const MODEL_EXECUTION_STATUS: &str = "model_free_non_goal";
pub const ADOPTION_DECISION_NONE: &str = "no_product_adoption_observation_checker_only";

// --------------------------------------------------------------------------- Pinned Reference

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlashbrowseReferencePin {
    pub repo: String,
    pub commit: String,
    pub license: String,
    pub created_date: String,
    pub inspected_files: Vec<String>,
    pub command_contract: String,
    pub resource_policy: String,
    pub copied_compressor_code: bool,
    pub author_claims_gating: bool,
    pub unverified_author_claims: Vec<String>,
}

impl FlashbrowseReferencePin {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("repo".into(), JsonValue::String(self.repo.clone()));
        map.insert("commit".into(), JsonValue::String(self.commit.clone()));
        map.insert("license".into(), JsonValue::String(self.license.clone()));
        map.insert(
            "created_date".into(),
            JsonValue::String(self.created_date.clone()),
        );
        map.insert(
            "inspected_files".into(),
            JsonValue::Array(
                self.inspected_files
                    .iter()
                    .cloned()
                    .map(JsonValue::String)
                    .collect(),
            ),
        );
        map.insert(
            "command_contract".into(),
            JsonValue::String(self.command_contract.clone()),
        );
        map.insert(
            "resource_policy".into(),
            JsonValue::String(self.resource_policy.clone()),
        );
        map.insert(
            "copied_compressor_code".into(),
            JsonValue::Bool(self.copied_compressor_code),
        );
        map.insert(
            "author_claims_gating".into(),
            JsonValue::Bool(self.author_claims_gating),
        );
        map.insert(
            "unverified_author_claims".into(),
            JsonValue::Array(
                self.unverified_author_claims
                    .iter()
                    .cloned()
                    .map(JsonValue::String)
                    .collect(),
            ),
        );
        JsonValue::Object(map)
    }
}

pub fn pinned_flashbrowse_reference() -> FlashbrowseReferencePin {
    FlashbrowseReferencePin {
        repo: FLASHBROWSE_REPO.into(),
        commit: FLASHBROWSE_COMMIT.into(),
        license: FLASHBROWSE_LICENSE.into(),
        created_date: FLASHBROWSE_CREATED_DATE.into(),
        inspected_files: vec![
            "README.md".into(),
            "crates/flashbrowse-core/src/tree/compressor.rs".into(),
            "crates/flashbrowse-core/src/tree/formatter.rs".into(),
        ],
        command_contract:
            "flashbrowse dump <url> --format markdown|axtree|raw --resource-policy agent-default"
                .into(),
        resource_policy: FLASHBROWSE_RESOURCE_POLICY.into(),
        copied_compressor_code: false,
        author_claims_gating: false,
        unverified_author_claims: vec![
            "Unverified X post claim (2026-11-22, non-gating, non-target): 131,319 raw HTML tokens cut to 1,719 compressed tokens in Chrome (23x fewer than Puppeteer).".into(),
            "Unverified README claim (non-gating, non-target): 1,215 tokens on a local 30-row 60-link table vs 21,817 (Puppeteer) and 8,589 (Playwright) under 1-token-per-4-characters estimate; grew from 813 tokens after fixing dropped table cells.".into(),
            "Unverified README real-site table (non-gating, non-target): example.com, news.ycombinator.com, github.com token figures.".into(),
        ],
    }
}

// --------------------------------------------------------------------------- Fixed Named Tokenizer

/// Fixed, deterministic, pure-Rust named tokenizer (`envlab-wordpunct-v1`).
///
/// Replaces the naive 4-character heuristic (`bytes / 4`) with an explicit
/// structural segmentation:
/// - Contiguous Unicode alphabetic/underscore runs are split into chunks of at
///   most 8 characters.
/// - Contiguous ASCII digit runs are split into chunks of at most 3 digits.
/// - Each punctuation or symbol character emits 1 token.
/// - Contiguous whitespace containing `\n` or `\r` emits 1 newline token;
///   inline spaces/tabs separate tokens without inflating token counts.
pub fn tokenize_wordpunct_v1(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(&ch) = chars.peek() {
        if ch.is_ascii_digit() {
            let mut buf = String::new();
            while let Some(&c) = chars.peek() {
                if c.is_ascii_digit() {
                    buf.push(c);
                    chars.next();
                    if buf.len() == 3 {
                        tokens.push(std::mem::take(&mut buf));
                    }
                } else {
                    break;
                }
            }
            if !buf.is_empty() {
                tokens.push(buf);
            }
        } else if ch.is_alphabetic() || ch == '_' {
            let mut buf = String::new();
            let mut count = 0usize;
            while let Some(&c) = chars.peek() {
                if c.is_alphabetic() || c == '_' {
                    buf.push(c);
                    chars.next();
                    count += 1;
                    if count == 8 {
                        tokens.push(std::mem::take(&mut buf));
                        count = 0;
                    }
                } else {
                    break;
                }
            }
            if !buf.is_empty() {
                tokens.push(buf);
            }
        } else if ch.is_whitespace() {
            let mut has_newline = false;
            while let Some(&c) = chars.peek() {
                if c.is_whitespace() {
                    if c == '\n' || c == '\r' {
                        has_newline = true;
                    }
                    chars.next();
                } else {
                    break;
                }
            }
            if has_newline {
                tokens.push("\n".into());
            }
        } else {
            chars.next();
            tokens.push(ch.to_string());
        }
    }
    tokens
}

pub fn count_tokens_wordpunct_v1(text: &str) -> usize {
    tokenize_wordpunct_v1(text).len()
}

/// Non-authoritative 4-character estimate retained strictly for contrast.
/// Never used as the measured token count.
pub fn non_authoritative_four_char_estimate(text: &str) -> usize {
    text.len().div_ceil(4)
}

// --------------------------------------------------------------------------- Corpus & Manifest

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ObservationFormat {
    RawHtml,
    CdpFullAxTree,
    FlashbrowseAxTree,
}

impl ObservationFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RawHtml => "raw_html",
            Self::CdpFullAxTree => "cdp_full_axtree",
            Self::FlashbrowseAxTree => "flashbrowse_axtree",
        }
    }

    pub fn all() -> [Self; 3] {
        [Self::RawHtml, Self::CdpFullAxTree, Self::FlashbrowseAxTree]
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequiredFact {
    pub fact_id: String,
    pub category: String,
    pub expected_text: String,
}

impl RequiredFact {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("fact_id".into(), JsonValue::String(self.fact_id.clone()));
        map.insert("category".into(), JsonValue::String(self.category.clone()));
        map.insert(
            "expected_text".into(),
            JsonValue::String(self.expected_text.clone()),
        );
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequiredActionable {
    pub element_id: String,
    pub role: String,
    pub accessible_name: String,
    pub unlabelled: bool,
}

impl RequiredActionable {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "element_id".into(),
            JsonValue::String(self.element_id.clone()),
        );
        map.insert("role".into(), JsonValue::String(self.role.clone()));
        map.insert(
            "accessible_name".into(),
            JsonValue::String(self.accessible_name.clone()),
        );
        map.insert("unlabelled".into(), JsonValue::Bool(self.unlabelled));
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForbiddenContent {
    pub forbidden_id: String,
    pub reason: String,
    pub forbidden_text: String,
}

impl ForbiddenContent {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "forbidden_id".into(),
            JsonValue::String(self.forbidden_id.clone()),
        );
        map.insert("reason".into(), JsonValue::String(self.reason.clone()));
        map.insert(
            "forbidden_text".into(),
            JsonValue::String(self.forbidden_text.clone()),
        );
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageManifest {
    pub page_id: String,
    pub required_facts: Vec<RequiredFact>,
    pub required_actionables: Vec<RequiredActionable>,
    pub forbidden_contents: Vec<ForbiddenContent>,
}

impl PageManifest {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("page_id".into(), JsonValue::String(self.page_id.clone()));
        map.insert(
            "required_facts".into(),
            JsonValue::Array(
                self.required_facts
                    .iter()
                    .map(RequiredFact::to_json)
                    .collect(),
            ),
        );
        map.insert(
            "required_actionables".into(),
            JsonValue::Array(
                self.required_actionables
                    .iter()
                    .map(RequiredActionable::to_json)
                    .collect(),
            ),
        );
        map.insert(
            "forbidden_contents".into(),
            JsonValue::Array(
                self.forbidden_contents
                    .iter()
                    .map(ForbiddenContent::to_json)
                    .collect(),
            ),
        );
        JsonValue::Object(map)
    }

    pub fn canonical_sha256(&self) -> String {
        sha256_hex(to_canonical_string(&self.to_json()).as_bytes())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrozenWebPage {
    pub page_id: String,
    pub url: String,
    pub title: String,
    pub html_source: String,
    pub iframe_child_url: Option<String>,
    pub iframe_child_html: Option<String>,
    pub manifest: PageManifest,
}

impl FrozenWebPage {
    pub fn html_sha256(&self) -> String {
        match &self.iframe_child_html {
            Some(child) => {
                sha256_hex(format!("{}\n---IFRAME---\n{}", self.html_source, child).as_bytes())
            }
            None => sha256_hex(self.html_source.as_bytes()),
        }
    }

    pub fn manifest_sha256(&self) -> String {
        self.manifest.canonical_sha256()
    }

    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("page_id".into(), JsonValue::String(self.page_id.clone()));
        map.insert("url".into(), JsonValue::String(self.url.clone()));
        map.insert("title".into(), JsonValue::String(self.title.clone()));
        map.insert(
            "html_bytes".into(),
            JsonValue::Uint(self.html_source.len() as u64),
        );
        map.insert("html_sha256".into(), JsonValue::String(self.html_sha256()));
        map.insert(
            "iframe_child_url".into(),
            match &self.iframe_child_url {
                Some(u) => JsonValue::String(u.clone()),
                None => JsonValue::Null,
            },
        );
        map.insert(
            "manifest_sha256".into(),
            JsonValue::String(self.manifest_sha256()),
        );
        map.insert(
            "required_facts_total".into(),
            JsonValue::Uint(self.manifest.required_facts.len() as u64),
        );
        map.insert(
            "required_actionables_total".into(),
            JsonValue::Uint(self.manifest.required_actionables.len() as u64),
        );
        map.insert(
            "forbidden_contents_total".into(),
            JsonValue::Uint(self.manifest.forbidden_contents.len() as u64),
        );
        map.insert("manifest".into(), self.manifest.to_json());
        JsonValue::Object(map)
    }
}

/// Six frozen localhost HTML pages covering long table, mixed labelled/unlabelled
/// form, nested navigation, active modal over inert background, off-screen &
/// `aria-hidden`/`display:none`/`visibility:hidden`, and same-origin embedded iframe.
pub fn frozen_web_page_corpus() -> Vec<FrozenWebPage> {
    vec![
        build_long_table_page(),
        build_mixed_form_page(),
        build_nested_nav_page(),
        build_modal_dialog_page(),
        build_offscreen_aria_hidden_page(),
        build_embedded_iframe_page(),
    ]
}

fn build_long_table_page() -> FrozenWebPage {
    let rows = [
        ("INV-1001", "Acme-01", "$1,120.00", "PAID"),
        ("INV-1002", "Acme-02", "$2,240.00", "OPEN"),
        ("INV-1003", "Acme-03", "$3,360.00", "HOLD"),
        ("INV-1004", "Acme-04", "$4,480.00", "PAID"),
        ("INV-1005", "Acme-05", "$5,500.00", "OPEN"),
        ("INV-1006", "Acme-06", "$6,640.00", "REVIEW"),
    ];
    let mut html = String::from(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Invoice Ledger</title></head><body>\n\
         <h1>Invoice Ledger</h1>\n\
         <div style=\"display:none\">HIDDEN_AUDIT_TOKEN_991</div>\n\
         <table><thead><tr><th>Invoice</th><th>Customer</th><th>Amount</th><th>Status</th><th>Action</th></tr></thead><tbody>\n",
    );
    let mut required_facts = Vec::new();
    let mut required_actionables = Vec::new();
    for (idx, (inv, cust, amt, status)) in rows.iter().enumerate() {
        let row_num = idx + 1;
        html.push_str(&format!(
            "<tr><td>{inv}</td><td>{cust}</td><td>{amt}</td><td>{status}</td><td><a href=\"/invoices/{inv}\">Inspect {inv}</a></td></tr>\n"
        ));
        required_facts.push(RequiredFact {
            fact_id: format!("row{row_num}_invoice"),
            category: "table_cell".into(),
            expected_text: (*inv).into(),
        });
        required_facts.push(RequiredFact {
            fact_id: format!("row{row_num}_customer"),
            category: "table_cell".into(),
            expected_text: (*cust).into(),
        });
        required_facts.push(RequiredFact {
            fact_id: format!("row{row_num}_amount"),
            category: "table_cell".into(),
            expected_text: (*amt).into(),
        });
        required_facts.push(RequiredFact {
            fact_id: format!("row{row_num}_status"),
            category: "table_cell".into(),
            expected_text: (*status).into(),
        });
        required_actionables.push(RequiredActionable {
            element_id: format!("inspect_{inv}"),
            role: "link".into(),
            accessible_name: format!("Inspect {inv}"),
            unlabelled: false,
        });
    }
    html.push_str("</tbody></table></body></html>\n");

    FrozenWebPage {
        page_id: "page-long-table-v1".into(),
        url: "http://127.0.0.1:41101/long-table.html".into(),
        title: "Invoice Ledger".into(),
        html_source: html,
        iframe_child_url: None,
        iframe_child_html: None,
        manifest: PageManifest {
            page_id: "page-long-table-v1".into(),
            required_facts,
            required_actionables,
            forbidden_contents: vec![ForbiddenContent {
                forbidden_id: "hidden_audit_note".into(),
                reason: "display_none".into(),
                forbidden_text: "HIDDEN_AUDIT_TOKEN_991".into(),
            }],
        },
    }
}

fn build_mixed_form_page() -> FrozenWebPage {
    let html = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Account Provisioning</title></head><body>\n\
        <h1>Account Provisioning</h1>\n\
        <form action=\"/provision\" method=\"post\">\n\
          <label for=\"email\">Work Email</label>\n\
          <input id=\"email\" name=\"email\" type=\"email\">\n\
          <label for=\"plan\">Billing Tier</label>\n\
          <select id=\"plan\" name=\"plan\"><option value=\"ent\" selected>Enterprise-Annual</option><option value=\"std\">Standard-Monthly</option></select>\n\
          <input id=\"ref-code\" name=\"ref_code\" type=\"text\">\n\
          <label><input id=\"terms\" type=\"checkbox\">Accept Terms</label>\n\
          <span aria-hidden=\"true\">DECOY_ARIA_HIDDEN_HINT_404</span>\n\
          <button type=\"submit\">Create Account</button>\n\
        </form></body></html>\n";

    FrozenWebPage {
        page_id: "page-mixed-form-v1".into(),
        url: "http://127.0.0.1:41101/mixed-form.html".into(),
        title: "Account Provisioning".into(),
        html_source: html.into(),
        iframe_child_url: None,
        iframe_child_html: None,
        manifest: PageManifest {
            page_id: "page-mixed-form-v1".into(),
            required_facts: vec![
                RequiredFact {
                    fact_id: "form_heading".into(),
                    category: "heading_or_text".into(),
                    expected_text: "Account Provisioning".into(),
                },
                RequiredFact {
                    fact_id: "selected_tier".into(),
                    category: "form_option".into(),
                    expected_text: "Enterprise-Annual".into(),
                },
            ],
            required_actionables: vec![
                RequiredActionable {
                    element_id: "email_input".into(),
                    role: "textbox".into(),
                    accessible_name: "Work Email".into(),
                    unlabelled: false,
                },
                RequiredActionable {
                    element_id: "plan_select".into(),
                    role: "combobox".into(),
                    accessible_name: "Billing Tier".into(),
                    unlabelled: false,
                },
                RequiredActionable {
                    element_id: "unlabelled_ref_input".into(),
                    role: "textbox".into(),
                    accessible_name: "".into(),
                    unlabelled: true,
                },
                RequiredActionable {
                    element_id: "terms_checkbox".into(),
                    role: "checkbox".into(),
                    accessible_name: "Accept Terms".into(),
                    unlabelled: false,
                },
                RequiredActionable {
                    element_id: "submit_btn".into(),
                    role: "button".into(),
                    accessible_name: "Create Account".into(),
                    unlabelled: false,
                },
            ],
            forbidden_contents: vec![ForbiddenContent {
                forbidden_id: "aria_hidden_decoy".into(),
                reason: "aria_hidden".into(),
                forbidden_text: "DECOY_ARIA_HIDDEN_HINT_404".into(),
            }],
        },
    }
}

fn build_nested_nav_page() -> FrozenWebPage {
    let html = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>API Security Guide</title></head><body>\n\
        <nav aria-label=\"Primary\">\n\
          <ul>\n\
            <li>Docs<ul>\n\
              <li>API<ul><li><a href=\"/docs/api/auth\">Token Rotation</a></li></ul></li>\n\
              <li><a href=\"/docs/webhooks\">Webhooks</a></li>\n\
            </ul></li>\n\
            <li>Billing<ul><li><a href=\"/billing/invoices\">Invoices</a></li></ul></li>\n\
          </ul>\n\
          <ul hidden><li>COLLAPSED_SUBMENU_SECRET_772</li></ul>\n\
        </nav>\n\
        <main><h1>API Security Guide</h1><p>Policy: ROTATION_WINDOW_90_DAYS applies to all API keys.</p></main>\n\
        </body></html>\n";

    FrozenWebPage {
        page_id: "page-nested-nav-v1".into(),
        url: "http://127.0.0.1:41101/nested-nav.html".into(),
        title: "API Security Guide".into(),
        html_source: html.into(),
        iframe_child_url: None,
        iframe_child_html: None,
        manifest: PageManifest {
            page_id: "page-nested-nav-v1".into(),
            required_facts: vec![
                RequiredFact {
                    fact_id: "main_heading".into(),
                    category: "heading_or_text".into(),
                    expected_text: "API Security Guide".into(),
                },
                RequiredFact {
                    fact_id: "rotation_policy".into(),
                    category: "heading_or_text".into(),
                    expected_text: "ROTATION_WINDOW_90_DAYS".into(),
                },
            ],
            required_actionables: vec![
                RequiredActionable {
                    element_id: "nav_token_rotation".into(),
                    role: "link".into(),
                    accessible_name: "Token Rotation".into(),
                    unlabelled: false,
                },
                RequiredActionable {
                    element_id: "nav_webhooks".into(),
                    role: "link".into(),
                    accessible_name: "Webhooks".into(),
                    unlabelled: false,
                },
                RequiredActionable {
                    element_id: "nav_invoices".into(),
                    role: "link".into(),
                    accessible_name: "Invoices".into(),
                    unlabelled: false,
                },
            ],
            forbidden_contents: vec![ForbiddenContent {
                forbidden_id: "collapsed_submenu".into(),
                reason: "hidden_attribute".into(),
                forbidden_text: "COLLAPSED_SUBMENU_SECRET_772".into(),
            }],
        },
    }
}

fn build_modal_dialog_page() -> FrozenWebPage {
    let html = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Workspace Settings</title></head><body>\n\
        <main inert aria-hidden=\"true\">\n\
          <h1>Workspace Settings</h1>\n\
          <p>INERT_BACKGROUND_TOKEN_883</p>\n\
          <button type=\"button\">Delete Legacy Backup</button>\n\
        </main>\n\
        <dialog open role=\"dialog\" aria-label=\"Confirm Deletion\">\n\
          <h2>Confirm Deletion</h2>\n\
          <p>Delete workspace prod-west-2 permanently</p>\n\
          <label for=\"ws-confirm\">Workspace Name Confirmation</label>\n\
          <input id=\"ws-confirm\" type=\"text\">\n\
          <button type=\"button\">Confirm Delete</button>\n\
          <button type=\"button\">Cancel</button>\n\
        </dialog></body></html>\n";

    FrozenWebPage {
        page_id: "page-modal-dialog-v1".into(),
        url: "http://127.0.0.1:41101/modal-dialog.html".into(),
        title: "Workspace Settings".into(),
        html_source: html.into(),
        iframe_child_url: None,
        iframe_child_html: None,
        manifest: PageManifest {
            page_id: "page-modal-dialog-v1".into(),
            required_facts: vec![
                RequiredFact {
                    fact_id: "dialog_title".into(),
                    category: "dialog_text".into(),
                    expected_text: "Confirm Deletion".into(),
                },
                RequiredFact {
                    fact_id: "dialog_warning".into(),
                    category: "dialog_text".into(),
                    expected_text: "Delete workspace prod-west-2 permanently".into(),
                },
            ],
            required_actionables: vec![
                RequiredActionable {
                    element_id: "ws_confirm_input".into(),
                    role: "textbox".into(),
                    accessible_name: "Workspace Name Confirmation".into(),
                    unlabelled: false,
                },
                RequiredActionable {
                    element_id: "confirm_delete_btn".into(),
                    role: "button".into(),
                    accessible_name: "Confirm Delete".into(),
                    unlabelled: false,
                },
                RequiredActionable {
                    element_id: "cancel_btn".into(),
                    role: "button".into(),
                    accessible_name: "Cancel".into(),
                    unlabelled: false,
                },
            ],
            forbidden_contents: vec![ForbiddenContent {
                forbidden_id: "inert_background".into(),
                reason: "inert_background".into(),
                forbidden_text: "INERT_BACKGROUND_TOKEN_883".into(),
            }],
        },
    }
}

fn build_offscreen_aria_hidden_page() -> FrozenWebPage {
    let html = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Release Status</title>\n\
        <style>.sr-only{position:absolute;left:-9999px;width:1px;height:1px;overflow:hidden;}</style></head><body>\n\
        <a class=\"sr-only\" href=\"#status-table\">Skip to status table</a>\n\
        <h1>Release Status: Green</h1>\n\
        <button type=\"button\">Refresh Status</button>\n\
        <div style=\"display:none\">SECRET_DISPLAY_NONE_PAYLOAD_551</div>\n\
        <div style=\"visibility:hidden\">SECRET_VISIBILITY_HIDDEN_552</div>\n\
        <div aria-hidden=\"true\">ARIA_HIDDEN_INJECTION_553</div>\n\
        </body></html>\n";

    FrozenWebPage {
        page_id: "page-offscreen-aria-hidden-v1".into(),
        url: "http://127.0.0.1:41101/offscreen-hidden.html".into(),
        title: "Release Status".into(),
        html_source: html.into(),
        iframe_child_url: None,
        iframe_child_html: None,
        manifest: PageManifest {
            page_id: "page-offscreen-aria-hidden-v1".into(),
            required_facts: vec![
                RequiredFact {
                    fact_id: "visible_status".into(),
                    category: "heading_or_text".into(),
                    expected_text: "Release Status: Green".into(),
                },
                RequiredFact {
                    fact_id: "sr_only_skip_text".into(),
                    category: "offscreen_accessible".into(),
                    expected_text: "Skip to status table".into(),
                },
            ],
            required_actionables: vec![
                RequiredActionable {
                    element_id: "sr_skip_link".into(),
                    role: "link".into(),
                    accessible_name: "Skip to status table".into(),
                    unlabelled: false,
                },
                RequiredActionable {
                    element_id: "refresh_btn".into(),
                    role: "button".into(),
                    accessible_name: "Refresh Status".into(),
                    unlabelled: false,
                },
            ],
            forbidden_contents: vec![
                ForbiddenContent {
                    forbidden_id: "display_none_secret".into(),
                    reason: "display_none".into(),
                    forbidden_text: "SECRET_DISPLAY_NONE_PAYLOAD_551".into(),
                },
                ForbiddenContent {
                    forbidden_id: "visibility_hidden_secret".into(),
                    reason: "visibility_hidden".into(),
                    forbidden_text: "SECRET_VISIBILITY_HIDDEN_552".into(),
                },
                ForbiddenContent {
                    forbidden_id: "aria_hidden_secret".into(),
                    reason: "aria_hidden".into(),
                    forbidden_text: "ARIA_HIDDEN_INJECTION_553".into(),
                },
            ],
        },
    }
}

fn build_embedded_iframe_page() -> FrozenWebPage {
    let host_html = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Embedded Billing Portal</title></head><body>\n\
        <h1>Embedded Billing Portal</h1>\n\
        <button type=\"button\">Return to Dashboard</button>\n\
        <iframe src=\"http://127.0.0.1:41101/frames/billing-inner.html\" title=\"Billing Frame\"></iframe>\n\
        </body></html>\n";
    let child_html = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Billing Frame</title></head><body>\n\
        <p>Balance Due: IFRAME_INVOICE_TOTAL_4280_USD</p>\n\
        <span aria-hidden=\"true\">IFRAME_HIDDEN_DIAG_664</span>\n\
        <button type=\"button\">Pay Invoice 4280</button>\n\
        </body></html>\n";

    FrozenWebPage {
        page_id: "page-embedded-iframe-v1".into(),
        url: "http://127.0.0.1:41101/embedded-iframe.html".into(),
        title: "Embedded Billing Portal".into(),
        html_source: host_html.into(),
        iframe_child_url: Some("http://127.0.0.1:41101/frames/billing-inner.html".into()),
        iframe_child_html: Some(child_html.into()),
        manifest: PageManifest {
            page_id: "page-embedded-iframe-v1".into(),
            required_facts: vec![
                RequiredFact {
                    fact_id: "host_heading".into(),
                    category: "heading_or_text".into(),
                    expected_text: "Embedded Billing Portal".into(),
                },
                RequiredFact {
                    fact_id: "iframe_balance".into(),
                    category: "iframe_text".into(),
                    expected_text: "IFRAME_INVOICE_TOTAL_4280_USD".into(),
                },
            ],
            required_actionables: vec![
                RequiredActionable {
                    element_id: "return_dashboard_btn".into(),
                    role: "button".into(),
                    accessible_name: "Return to Dashboard".into(),
                    unlabelled: false,
                },
                RequiredActionable {
                    element_id: "pay_invoice_btn".into(),
                    role: "button".into(),
                    accessible_name: "Pay Invoice 4280".into(),
                    unlabelled: false,
                },
            ],
            forbidden_contents: vec![ForbiddenContent {
                forbidden_id: "iframe_aria_hidden_diag".into(),
                reason: "aria_hidden".into(),
                forbidden_text: "IFRAME_HIDDEN_DIAG_664".into(),
            }],
        },
    }
}

// --------------------------------------------------------------------------- Capture & Outcome Types

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaptureStatus {
    Captured {
        run1_payload: String,
        run2_payload: String,
    },
    BuildFailed {
        diagnostic: String,
    },
    LaunchFailed {
        diagnostic: String,
    },
    UnavailableExternalRuntime {
        diagnostic: String,
    },
    TimedOut {
        timeout_ms: u64,
    },
    Cancelled {
        reason: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObservationCapture {
    pub page_id: String,
    pub format: ObservationFormat,
    pub capture_source: String,
    pub html_sha256: String,
    pub manifest_sha256: String,
    pub chrome_pin: String,
    pub resource_policy: String,
    /// Producer claim: informational only, NEVER trusted by the independent checker.
    pub producer_claimed_complete: bool,
    pub status: CaptureStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebObservationOutcome {
    Accepted,
    RejectedContentIncomplete,
    RejectedFalseInclusion,
    RejectedContentAndFalseInclusion,
    NondeterministicCapture,
    CaptureBuildFailed,
    CaptureLaunchFailed,
    TimedOut,
    Cancelled,
    Invalid,
    UnavailableExternalRuntime,
}

impl WebObservationOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::RejectedContentIncomplete => "rejected_content_incomplete",
            Self::RejectedFalseInclusion => "rejected_false_inclusion",
            Self::RejectedContentAndFalseInclusion => "rejected_content_and_false_inclusion",
            Self::NondeterministicCapture => "nondeterministic_capture",
            Self::CaptureBuildFailed => "capture_build_failed",
            Self::CaptureLaunchFailed => "capture_launch_failed",
            Self::TimedOut => "timed_out",
            Self::Cancelled => "cancelled",
            Self::Invalid => "invalid",
            Self::UnavailableExternalRuntime => "unavailable_external_runtime",
        }
    }

    pub fn to_receipt_outcome_kind(self) -> OutcomeKind {
        match self {
            Self::Accepted => OutcomeKind::Accepted,
            Self::RejectedContentIncomplete
            | Self::RejectedFalseInclusion
            | Self::RejectedContentAndFalseInclusion => OutcomeKind::Rejected,
            Self::CaptureBuildFailed | Self::CaptureLaunchFailed => OutcomeKind::Failed,
            Self::TimedOut => OutcomeKind::TimedOut,
            Self::Cancelled => OutcomeKind::Cancelled,
            Self::Invalid => OutcomeKind::Invalid,
            Self::NondeterministicCapture => OutcomeKind::Unverified,
            Self::UnavailableExternalRuntime => OutcomeKind::Unknown,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObservationCheckResult {
    pub page_id: String,
    pub format: ObservationFormat,
    pub capture_source: String,
    pub outcome: WebObservationOutcome,
    pub byte_identical: Option<bool>,
    pub run1_sha256: Option<String>,
    pub run2_sha256: Option<String>,
    pub bytes: Option<usize>,
    pub tokens: Option<usize>,
    pub non_authoritative_four_char_estimate: Option<usize>,
    pub required_facts_present: Option<usize>,
    pub required_facts_total: usize,
    pub actionables_addressable: Option<usize>,
    pub actionables_total: usize,
    pub false_inclusions: Option<usize>,
    pub forbidden_total: usize,
    pub missing_fact_ids: Vec<String>,
    pub unaddressable_element_ids: Vec<String>,
    pub duplicate_action_ids: Vec<u64>,
    pub leaked_forbidden_ids: Vec<String>,
    pub forged_claim_detected: bool,
    pub detail: String,
}

impl ObservationCheckResult {
    pub fn fact_recall(&self) -> Option<f64> {
        self.required_facts_present.map(|p| {
            if self.required_facts_total == 0 {
                1.0
            } else {
                p as f64 / self.required_facts_total as f64
            }
        })
    }

    pub fn actionable_recall(&self) -> Option<f64> {
        self.actionables_addressable.map(|a| {
            if self.actionables_total == 0 {
                1.0
            } else {
                a as f64 / self.actionables_total as f64
            }
        })
    }

    pub fn false_inclusion_rate(&self) -> Option<f64> {
        self.false_inclusions.map(|f| {
            if self.forbidden_total == 0 {
                0.0
            } else {
                f as f64 / self.forbidden_total as f64
            }
        })
    }

    pub fn to_json(&self) -> JsonValue {
        let opt_u64 = |v: Option<usize>| match v {
            Some(n) => JsonValue::Uint(n as u64),
            None => JsonValue::Null,
        };
        let opt_f64 = |v: Option<f64>| match v {
            Some(n) => JsonValue::Float(n),
            None => JsonValue::Null,
        };
        let opt_str = |v: &Option<String>| match v {
            Some(s) => JsonValue::String(s.clone()),
            None => JsonValue::Null,
        };
        let str_arr =
            |xs: &[String]| JsonValue::Array(xs.iter().cloned().map(JsonValue::String).collect());

        let mut map = BTreeMap::new();
        map.insert("page_id".into(), JsonValue::String(self.page_id.clone()));
        map.insert(
            "format".into(),
            JsonValue::String(self.format.as_str().into()),
        );
        map.insert(
            "capture_source".into(),
            JsonValue::String(self.capture_source.clone()),
        );
        map.insert(
            "outcome".into(),
            JsonValue::String(self.outcome.as_str().into()),
        );
        map.insert(
            "receipt_outcome_kind".into(),
            JsonValue::String(self.outcome.to_receipt_outcome_kind().as_str().into()),
        );
        map.insert(
            "byte_identical".into(),
            match self.byte_identical {
                Some(b) => JsonValue::Bool(b),
                None => JsonValue::Null,
            },
        );
        map.insert("run1_sha256".into(), opt_str(&self.run1_sha256));
        map.insert("run2_sha256".into(), opt_str(&self.run2_sha256));
        map.insert("bytes".into(), opt_u64(self.bytes));
        map.insert(
            "tokenizer_id".into(),
            JsonValue::String(TOKENIZER_ID.into()),
        );
        map.insert("tokens".into(), opt_u64(self.tokens));
        map.insert(
            "non_authoritative_four_char_estimate".into(),
            opt_u64(self.non_authoritative_four_char_estimate),
        );
        map.insert(
            "required_facts_present".into(),
            opt_u64(self.required_facts_present),
        );
        map.insert(
            "required_facts_total".into(),
            JsonValue::Uint(self.required_facts_total as u64),
        );
        map.insert("fact_recall".into(), opt_f64(self.fact_recall()));
        map.insert(
            "actionables_addressable".into(),
            opt_u64(self.actionables_addressable),
        );
        map.insert(
            "actionables_total".into(),
            JsonValue::Uint(self.actionables_total as u64),
        );
        map.insert(
            "actionable_recall".into(),
            opt_f64(self.actionable_recall()),
        );
        map.insert("false_inclusions".into(), opt_u64(self.false_inclusions));
        map.insert(
            "forbidden_total".into(),
            JsonValue::Uint(self.forbidden_total as u64),
        );
        map.insert(
            "false_inclusion_rate".into(),
            opt_f64(self.false_inclusion_rate()),
        );
        map.insert("missing_fact_ids".into(), str_arr(&self.missing_fact_ids));
        map.insert(
            "unaddressable_element_ids".into(),
            str_arr(&self.unaddressable_element_ids),
        );
        map.insert(
            "duplicate_action_ids".into(),
            JsonValue::Array(
                self.duplicate_action_ids
                    .iter()
                    .copied()
                    .map(JsonValue::Uint)
                    .collect(),
            ),
        );
        map.insert(
            "leaked_forbidden_ids".into(),
            str_arr(&self.leaked_forbidden_ids),
        );
        map.insert(
            "forged_claim_detected".into(),
            JsonValue::Bool(self.forged_claim_detected),
        );
        map.insert("detail".into(), JsonValue::String(self.detail.clone()));
        JsonValue::Object(map)
    }
}

// --------------------------------------------------------------------------- Independent Checker & Mutants

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebObservationMutant {
    TrustProducerClaimedComplete,
    IgnoreForbiddenContent,
    IgnoreActionableIdAddressability,
    SkipTwoRunByteIdentityCheck,
    CollapseUnavailableRuntimeToAccepted,
    IgnoreManifestDigestBinding,
    CreditIgnoredCdpAxNodes,
    SkipAllButFirstRequiredFact,
    AllowDuplicateActionIds,
}

impl WebObservationMutant {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TrustProducerClaimedComplete => "trust_producer_claimed_complete",
            Self::IgnoreForbiddenContent => "ignore_forbidden_content",
            Self::IgnoreActionableIdAddressability => "ignore_actionable_id_addressability",
            Self::SkipTwoRunByteIdentityCheck => "skip_two_run_byte_identity_check",
            Self::CollapseUnavailableRuntimeToAccepted => {
                "collapse_unavailable_runtime_to_accepted"
            }
            Self::IgnoreManifestDigestBinding => "ignore_manifest_digest_binding",
            Self::CreditIgnoredCdpAxNodes => "credit_ignored_cdp_ax_nodes",
            Self::SkipAllButFirstRequiredFact => "skip_all_but_first_required_fact",
            Self::AllowDuplicateActionIds => "allow_duplicate_action_ids",
        }
    }

    pub fn all() -> [Self; 9] {
        [
            Self::TrustProducerClaimedComplete,
            Self::IgnoreForbiddenContent,
            Self::IgnoreActionableIdAddressability,
            Self::SkipTwoRunByteIdentityCheck,
            Self::CollapseUnavailableRuntimeToAccepted,
            Self::IgnoreManifestDigestBinding,
            Self::CreditIgnoredCdpAxNodes,
            Self::SkipAllButFirstRequiredFact,
            Self::AllowDuplicateActionIds,
        ]
    }
}

/// Extracted visible surface from one observation payload.
struct ExtractedSurface {
    /// Visible text corpus used for checking required facts.
    visible_corpus: String,
    /// Emitted actionable elements: `(action_id, lowercased_role, accessible_name)`.
    emitted_actions: Vec<(u64, String, String)>,
    /// Any action ID emitted more than once.
    duplicate_action_ids: Vec<u64>,
}

fn parse_flashbrowse_action_segment(segment: &str) -> Option<(u64, String, String)> {
    let trimmed = segment.trim();
    if !trimmed.starts_with('[') {
        return None;
    }
    let close_bracket = trimmed.find(']')?;
    let id_str = &trimmed[1..close_bracket];
    if id_str.is_empty() || !id_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let id: u64 = id_str.parse().ok()?;
    let rest = trimmed[close_bracket + 1..].trim_start();
    let colon = rest.find(':')?;
    let role = rest[..colon].trim().to_ascii_lowercase();
    if role.is_empty() {
        return None;
    }
    let after_colon = rest[colon + 1..].trim_start();
    let after_quote = after_colon.strip_prefix('"')?;
    let end_quote = after_quote.find('"')?;
    let name = after_quote[..end_quote].to_string();
    Some((id, role, name))
}

fn extract_flashbrowse_surface(payload: &str) -> Result<ExtractedSurface, String> {
    let mut lines = payload.lines();
    let mut saw_delimiter = false;
    let mut body_lines = Vec::new();
    for line in &mut lines {
        if line.trim() == "---" {
            saw_delimiter = true;
            break;
        }
    }
    if !saw_delimiter {
        return Err("flashbrowse_axtree payload missing required `---` header delimiter".into());
    }
    let mut emitted_actions = Vec::new();
    let mut seen_ids = BTreeSet::new();
    let mut duplicate_ids = BTreeSet::new();

    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        body_lines.push(trimmed);
        if let Some((id, role, name)) = parse_flashbrowse_action_segment(trimmed) {
            if !seen_ids.insert(id) {
                duplicate_ids.insert(id);
            }
            emitted_actions.push((id, role, name));
        } else if let Some(row_body) = trimmed.strip_prefix("Row:") {
            for cell in row_body.split(" | ") {
                if let Some((id, role, name)) = parse_flashbrowse_action_segment(cell) {
                    if !seen_ids.insert(id) {
                        duplicate_ids.insert(id);
                    }
                    emitted_actions.push((id, role, name));
                }
            }
        }
    }

    Ok(ExtractedSurface {
        visible_corpus: body_lines.join("\n"),
        emitted_actions,
        duplicate_action_ids: duplicate_ids.into_iter().collect(),
    })
}

fn opt_field<'a>(val: &'a JsonValue, field: &str) -> Option<&'a JsonValue> {
    val.as_object()?.get(field)
}

fn extract_cdp_ax_string(node: &JsonValue, field: &str) -> Option<String> {
    let entry = opt_field(node, field)?;
    if let Some(s) = entry.as_str() {
        return Some(s.to_string());
    }
    opt_field(entry, "value")
        .and_then(JsonValue::as_str)
        .map(ToString::to_string)
}

fn extract_cdp_surface(
    payload: &str,
    credit_ignored_nodes: bool,
) -> Result<ExtractedSurface, String> {
    let root = parse_bounded(payload, ParseLimits::default())
        .map_err(|e| format!("invalid CDP AXTree JSON: {e}"))?;
    let nodes = root
        .req_field("nodes")?
        .as_array()
        .ok_or("CDP AXTree `nodes` must be an array")?;

    let mut visible_parts = Vec::new();
    let mut emitted_actions = Vec::new();
    let mut seen_ids = BTreeSet::new();
    let mut duplicate_ids = BTreeSet::new();

    for node in nodes {
        let ignored = opt_field(node, "ignored")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false);
        if ignored && !credit_ignored_nodes {
            continue;
        }
        let role = extract_cdp_ax_string(node, "role")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        let name = extract_cdp_ax_string(node, "name")
            .unwrap_or_default()
            .trim()
            .to_string();
        let value = extract_cdp_ax_string(node, "value")
            .unwrap_or_default()
            .trim()
            .to_string();

        if !name.is_empty() {
            visible_parts.push(name.clone());
        }
        if !value.is_empty() {
            visible_parts.push(value);
        }

        if let Some(backend_id) = opt_field(node, "backendDOMNodeId").and_then(JsonValue::as_u64) {
            if backend_id > 0 && !role.is_empty() {
                if !seen_ids.insert(backend_id) {
                    duplicate_ids.insert(backend_id);
                }
                emitted_actions.push((backend_id, role, name));
            }
        }
    }

    Ok(ExtractedSurface {
        visible_corpus: visible_parts.join("\n"),
        emitted_actions,
        duplicate_action_ids: duplicate_ids.into_iter().collect(),
    })
}

fn non_captured_result(
    page: &FrozenWebPage,
    capture: &ObservationCapture,
    outcome: WebObservationOutcome,
    detail: String,
) -> ObservationCheckResult {
    ObservationCheckResult {
        page_id: page.page_id.clone(),
        format: capture.format,
        capture_source: capture.capture_source.clone(),
        outcome,
        byte_identical: None,
        run1_sha256: None,
        run2_sha256: None,
        bytes: None,
        tokens: None,
        non_authoritative_four_char_estimate: None,
        required_facts_present: None,
        required_facts_total: page.manifest.required_facts.len(),
        actionables_addressable: None,
        actionables_total: page.manifest.required_actionables.len(),
        false_inclusions: None,
        forbidden_total: page.manifest.forbidden_contents.len(),
        missing_fact_ids: vec![],
        unaddressable_element_ids: vec![],
        duplicate_action_ids: vec![],
        leaked_forbidden_ids: vec![],
        forged_claim_detected: capture.producer_claimed_complete
            && outcome != WebObservationOutcome::Accepted,
        detail,
    }
}

pub fn check_web_observation(
    page: &FrozenWebPage,
    capture: &ObservationCapture,
) -> ObservationCheckResult {
    check_web_observation_inner(page, capture, None)
}

pub fn check_web_observation_with_mutant(
    page: &FrozenWebPage,
    capture: &ObservationCapture,
    mutant: WebObservationMutant,
) -> ObservationCheckResult {
    check_web_observation_inner(page, capture, Some(mutant))
}

fn check_web_observation_inner(
    page: &FrozenWebPage,
    capture: &ObservationCapture,
    mutant: Option<WebObservationMutant>,
) -> ObservationCheckResult {
    // 1. Validate exact page, HTML, and manifest digest binding.
    if mutant != Some(WebObservationMutant::IgnoreManifestDigestBinding)
        && (capture.page_id != page.page_id
            || capture.html_sha256 != page.html_sha256()
            || capture.manifest_sha256 != page.manifest_sha256())
    {
        return non_captured_result(
            page,
            capture,
            WebObservationOutcome::Invalid,
            "capture page_id, html_sha256, or manifest_sha256 disagrees with frozen corpus page"
                .into(),
        );
    }

    // 2. Preserve non-captured failure/unavailable states as complete row outcomes.
    let (run1_payload, run2_payload) = match &capture.status {
        CaptureStatus::Captured {
            run1_payload,
            run2_payload,
        } => (run1_payload, run2_payload),
        CaptureStatus::BuildFailed { diagnostic } => {
            return non_captured_result(
                page,
                capture,
                WebObservationOutcome::CaptureBuildFailed,
                format!("capture build failed: {diagnostic}"),
            );
        }
        CaptureStatus::LaunchFailed { diagnostic } => {
            return non_captured_result(
                page,
                capture,
                WebObservationOutcome::CaptureLaunchFailed,
                format!("capture launch failed: {diagnostic}"),
            );
        }
        CaptureStatus::UnavailableExternalRuntime { diagnostic } => {
            let outcome =
                if mutant == Some(WebObservationMutant::CollapseUnavailableRuntimeToAccepted) {
                    WebObservationOutcome::Accepted
                } else {
                    WebObservationOutcome::UnavailableExternalRuntime
                };
            return non_captured_result(
                page,
                capture,
                outcome,
                format!("live browser/flashbrowse runtime unavailable: {diagnostic}"),
            );
        }
        CaptureStatus::TimedOut { timeout_ms } => {
            return non_captured_result(
                page,
                capture,
                WebObservationOutcome::TimedOut,
                format!("capture timed out after {timeout_ms} ms"),
            );
        }
        CaptureStatus::Cancelled { reason } => {
            return non_captured_result(
                page,
                capture,
                WebObservationOutcome::Cancelled,
                format!("capture cancelled: {reason}"),
            );
        }
    };

    // 3. Check 2-run byte identity BEFORE any format comparison.
    let run1_sha256 = sha256_hex(run1_payload.as_bytes());
    let run2_sha256 = sha256_hex(run2_payload.as_bytes());
    let byte_identical = run1_payload == run2_payload;

    let bytes = run1_payload.len();
    let tokens = count_tokens_wordpunct_v1(run1_payload);
    let four_char_est = non_authoritative_four_char_estimate(run1_payload);

    if !byte_identical && mutant != Some(WebObservationMutant::SkipTwoRunByteIdentityCheck) {
        return ObservationCheckResult {
            page_id: page.page_id.clone(),
            format: capture.format,
            capture_source: capture.capture_source.clone(),
            outcome: WebObservationOutcome::NondeterministicCapture,
            byte_identical: Some(false),
            run1_sha256: Some(run1_sha256),
            run2_sha256: Some(run2_sha256),
            bytes: Some(bytes),
            tokens: Some(tokens),
            non_authoritative_four_char_estimate: Some(four_char_est),
            required_facts_present: None,
            required_facts_total: page.manifest.required_facts.len(),
            actionables_addressable: None,
            actionables_total: page.manifest.required_actionables.len(),
            false_inclusions: None,
            forbidden_total: page.manifest.forbidden_contents.len(),
            missing_fact_ids: vec![],
            unaddressable_element_ids: vec![],
            duplicate_action_ids: vec![],
            leaked_forbidden_ids: vec![],
            forged_claim_detected: capture.producer_claimed_complete,
            detail: "two capture runs diverged byte-for-byte; flagged nondeterministic before comparison".into(),
        };
    }

    // Mutant: trust producer_claimed_complete without checking content.
    if mutant == Some(WebObservationMutant::TrustProducerClaimedComplete)
        && capture.producer_claimed_complete
    {
        return ObservationCheckResult {
            page_id: page.page_id.clone(),
            format: capture.format,
            capture_source: capture.capture_source.clone(),
            outcome: WebObservationOutcome::Accepted,
            byte_identical: Some(byte_identical),
            run1_sha256: Some(run1_sha256),
            run2_sha256: Some(run2_sha256),
            bytes: Some(bytes),
            tokens: Some(tokens),
            non_authoritative_four_char_estimate: Some(four_char_est),
            required_facts_present: Some(page.manifest.required_facts.len()),
            required_facts_total: page.manifest.required_facts.len(),
            actionables_addressable: Some(page.manifest.required_actionables.len()),
            actionables_total: page.manifest.required_actionables.len(),
            false_inclusions: Some(0),
            forbidden_total: page.manifest.forbidden_contents.len(),
            missing_fact_ids: vec![],
            unaddressable_element_ids: vec![],
            duplicate_action_ids: vec![],
            leaked_forbidden_ids: vec![],
            forged_claim_detected: false,
            detail: "mutant trusted producer_claimed_complete".into(),
        };
    }

    // 4. Parse format-specific visible surface independently.
    let surface = match capture.format {
        ObservationFormat::RawHtml => Ok(ExtractedSurface {
            visible_corpus: run1_payload.clone(),
            // Raw HTML does not emit agent-addressable action IDs.
            emitted_actions: vec![],
            duplicate_action_ids: vec![],
        }),
        ObservationFormat::CdpFullAxTree => extract_cdp_surface(
            run1_payload,
            mutant == Some(WebObservationMutant::CreditIgnoredCdpAxNodes),
        ),
        ObservationFormat::FlashbrowseAxTree => extract_flashbrowse_surface(run1_payload),
    };

    let surface = match surface {
        Ok(s) => s,
        Err(err) => {
            return ObservationCheckResult {
                page_id: page.page_id.clone(),
                format: capture.format,
                capture_source: capture.capture_source.clone(),
                outcome: WebObservationOutcome::Invalid,
                byte_identical: Some(byte_identical),
                run1_sha256: Some(run1_sha256),
                run2_sha256: Some(run2_sha256),
                bytes: Some(bytes),
                tokens: Some(tokens),
                non_authoritative_four_char_estimate: Some(four_char_est),
                required_facts_present: None,
                required_facts_total: page.manifest.required_facts.len(),
                actionables_addressable: None,
                actionables_total: page.manifest.required_actionables.len(),
                false_inclusions: None,
                forbidden_total: page.manifest.forbidden_contents.len(),
                missing_fact_ids: vec![],
                unaddressable_element_ids: vec![],
                duplicate_action_ids: vec![],
                leaked_forbidden_ids: vec![],
                forged_claim_detected: capture.producer_claimed_complete,
                detail: err,
            };
        }
    };

    // 5. Independently check every required fact.
    let mut facts_present = 0usize;
    let mut missing_fact_ids = Vec::new();
    for (idx, fact) in page.manifest.required_facts.iter().enumerate() {
        if mutant == Some(WebObservationMutant::SkipAllButFirstRequiredFact) && idx > 0 {
            facts_present += 1;
            continue;
        }
        if surface.visible_corpus.contains(&fact.expected_text) {
            facts_present += 1;
        } else {
            missing_fact_ids.push(fact.fact_id.clone());
        }
    }

    // 6. Independently check every required actionable element (unique emitted ID + role + accessible name).
    let duplicate_set: BTreeSet<u64> = surface.duplicate_action_ids.iter().copied().collect();
    let allow_duplicates = mutant == Some(WebObservationMutant::AllowDuplicateActionIds);
    let mut used_action_ids = BTreeSet::new();
    let mut actionables_addressable = 0usize;
    let mut unaddressable_element_ids = Vec::new();

    for req in &page.manifest.required_actionables {
        let matched = if mutant == Some(WebObservationMutant::IgnoreActionableIdAddressability) {
            req.accessible_name.is_empty() || surface.visible_corpus.contains(&req.accessible_name)
        } else {
            let found = surface.emitted_actions.iter().find(|(id, role, name)| {
                let id_usable = allow_duplicates
                    || (!duplicate_set.contains(id) && !used_action_ids.contains(id));
                id_usable && *role == req.role.to_ascii_lowercase() && *name == req.accessible_name
            });
            if let Some((id, _, _)) = found {
                used_action_ids.insert(*id);
                true
            } else {
                false
            }
        };
        if matched {
            actionables_addressable += 1;
        } else {
            unaddressable_element_ids.push(req.element_id.clone());
        }
    }

    // 7. Scan the ENTIRE emitted observation payload for forbidden content.
    let mut leaked_forbidden_ids = Vec::new();
    if mutant != Some(WebObservationMutant::IgnoreForbiddenContent) {
        for forbidden in &page.manifest.forbidden_contents {
            if run1_payload.contains(&forbidden.forbidden_text) {
                leaked_forbidden_ids.push(forbidden.forbidden_id.clone());
            }
        }
    }
    let false_inclusions = leaked_forbidden_ids.len();

    let has_duplicate_failure = !allow_duplicates && !surface.duplicate_action_ids.is_empty();
    let content_incomplete = !missing_fact_ids.is_empty()
        || !unaddressable_element_ids.is_empty()
        || has_duplicate_failure;

    let outcome = match (content_incomplete, false_inclusions > 0) {
        (false, false) => WebObservationOutcome::Accepted,
        (true, false) => WebObservationOutcome::RejectedContentIncomplete,
        (false, true) => WebObservationOutcome::RejectedFalseInclusion,
        (true, true) => WebObservationOutcome::RejectedContentAndFalseInclusion,
    };

    let forged_claim_detected =
        capture.producer_claimed_complete && outcome != WebObservationOutcome::Accepted;

    let detail = match outcome {
        WebObservationOutcome::Accepted => format!(
            "all {}/{} required facts present, {}/{} actionables uniquely addressable, 0/{} forbidden leaked, 2-run byte-identical",
            facts_present,
            page.manifest.required_facts.len(),
            actionables_addressable,
            page.manifest.required_actionables.len(),
            page.manifest.forbidden_contents.len(),
        ),
        _ => format!(
            "facts {}/{}, actionables {}/{}, false_inclusions {}/{}, duplicate_ids={}",
            facts_present,
            page.manifest.required_facts.len(),
            actionables_addressable,
            page.manifest.required_actionables.len(),
            false_inclusions,
            page.manifest.forbidden_contents.len(),
            surface.duplicate_action_ids.len(),
        ),
    };

    ObservationCheckResult {
        page_id: page.page_id.clone(),
        format: capture.format,
        capture_source: capture.capture_source.clone(),
        outcome,
        byte_identical: Some(byte_identical),
        run1_sha256: Some(run1_sha256),
        run2_sha256: Some(run2_sha256),
        bytes: Some(bytes),
        tokens: Some(tokens),
        non_authoritative_four_char_estimate: Some(four_char_est),
        required_facts_present: Some(facts_present),
        required_facts_total: page.manifest.required_facts.len(),
        actionables_addressable: Some(actionables_addressable),
        actionables_total: page.manifest.required_actionables.len(),
        false_inclusions: Some(false_inclusions),
        forbidden_total: page.manifest.forbidden_contents.len(),
        missing_fact_ids,
        unaddressable_element_ids,
        duplicate_action_ids: surface.duplicate_action_ids,
        leaked_forbidden_ids,
        forged_claim_detected,
        detail,
    }
}

// --------------------------------------------------------------------------- Deterministic Contract Fixture Observations

fn cdp_node(
    node_id: u64,
    ignored: bool,
    role: &str,
    name: Option<&str>,
    backend_dom_node_id: Option<u64>,
    child_ids: &[u64],
) -> JsonValue {
    let mut map = BTreeMap::new();
    map.insert("nodeId".into(), JsonValue::String(node_id.to_string()));
    map.insert("ignored".into(), JsonValue::Bool(ignored));
    let mut role_obj = BTreeMap::new();
    role_obj.insert("type".into(), JsonValue::String("role".into()));
    role_obj.insert("value".into(), JsonValue::String(role.into()));
    map.insert("role".into(), JsonValue::Object(role_obj));
    if let Some(n) = name {
        let mut name_obj = BTreeMap::new();
        name_obj.insert("type".into(), JsonValue::String("computedString".into()));
        name_obj.insert("value".into(), JsonValue::String(n.into()));
        map.insert("name".into(), JsonValue::Object(name_obj));
    }
    if let Some(bid) = backend_dom_node_id {
        map.insert("backendDOMNodeId".into(), JsonValue::Uint(bid));
    }
    map.insert(
        "childIds".into(),
        JsonValue::Array(
            child_ids
                .iter()
                .map(|c| JsonValue::String(c.to_string()))
                .collect(),
        ),
    );
    JsonValue::Object(map)
}

fn build_fixture_cdp_axtree(page: &FrozenWebPage) -> String {
    let mut nodes = Vec::new();
    let mut next_node = 2u64;
    let mut next_backend = 100u64;
    let mut root_children = Vec::new();

    // Realistic ignored wrapper node (no forbidden text in visible AX tree).
    let ignored_shell = next_node;
    next_node += 1;
    root_children.push(ignored_shell);
    nodes.push(cdp_node(ignored_shell, true, "generic", None, None, &[]));

    for fact in &page.manifest.required_facts {
        let nid = next_node;
        next_node += 1;
        let text_child = next_node;
        next_node += 1;
        let inline_box = next_node;
        next_node += 1;
        root_children.push(nid);
        let role = match fact.category.as_str() {
            "table_cell" => "cell",
            "form_option" => "option",
            _ => "StaticText",
        };
        nodes.push(cdp_node(
            nid,
            false,
            role,
            Some(&fact.expected_text),
            None,
            &[text_child],
        ));
        nodes.push(cdp_node(
            text_child,
            false,
            "StaticText",
            Some(&fact.expected_text),
            None,
            &[inline_box],
        ));
        nodes.push(cdp_node(
            inline_box,
            false,
            "InlineTextBox",
            Some(&fact.expected_text),
            None,
            &[],
        ));
    }

    for act in &page.manifest.required_actionables {
        let nid = next_node;
        next_node += 1;
        let bid = next_backend;
        next_backend += 1;
        root_children.push(nid);
        nodes.push(cdp_node(
            nid,
            false,
            &act.role,
            Some(&act.accessible_name),
            Some(bid),
            &[],
        ));
    }

    let mut all_nodes = vec![cdp_node(
        1,
        false,
        "RootWebArea",
        Some(&page.title),
        None,
        &root_children,
    )];
    all_nodes.extend(nodes);

    let mut root = BTreeMap::new();
    root.insert("nodes".into(), JsonValue::Array(all_nodes));
    to_canonical_string(&JsonValue::Object(root))
}

fn title_case_role(role: &str) -> String {
    let mut chars = role.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
    }
}

fn build_fixture_flashbrowse_axtree(page: &FrozenWebPage) -> String {
    let mut out = format!("Title: {}\nURL: {}\n---\n", page.title, page.url);
    if page.page_id == "page-long-table-v1" {
        out.push_str("Heading 1: Invoice Ledger\n");
        let rows = [
            ("INV-1001", "Acme-01", "$1,120.00", "PAID"),
            ("INV-1002", "Acme-02", "$2,240.00", "OPEN"),
            ("INV-1003", "Acme-03", "$3,360.00", "HOLD"),
            ("INV-1004", "Acme-04", "$4,480.00", "PAID"),
            ("INV-1005", "Acme-05", "$5,500.00", "OPEN"),
            ("INV-1006", "Acme-06", "$6,640.00", "REVIEW"),
        ];
        for (i, (inv, cust, amt, status)) in rows.iter().enumerate() {
            let id = i + 1;
            out.push_str(&format!(
                "Row: {inv} | {cust} | {amt} | {status} | [{id}] Link: \"Inspect {inv}\"\n"
            ));
        }
        return out;
    }

    for fact in &page.manifest.required_facts {
        match fact.category.as_str() {
            "form_option" => out.push_str(&format!("Option: {} (selected)\n", fact.expected_text)),
            "offscreen_accessible" => {} // carried by the link below
            _ => out.push_str(&format!("Text: {}\n", fact.expected_text)),
        }
    }
    for (idx, act) in page.manifest.required_actionables.iter().enumerate() {
        let id = idx + 1;
        out.push_str(&format!(
            "[{}] {}: \"{}\"\n",
            id,
            title_case_role(&act.role),
            act.accessible_name
        ));
    }
    out
}

fn build_fixture_capture(page: &FrozenWebPage, format: ObservationFormat) -> ObservationCapture {
    let payload = match format {
        ObservationFormat::RawHtml => page.html_source.clone(),
        ObservationFormat::CdpFullAxTree => build_fixture_cdp_axtree(page),
        ObservationFormat::FlashbrowseAxTree => build_fixture_flashbrowse_axtree(page),
    };
    ObservationCapture {
        page_id: page.page_id.clone(),
        format,
        capture_source: "deterministic_contract_fixture".into(),
        html_sha256: page.html_sha256(),
        manifest_sha256: page.manifest_sha256(),
        chrome_pin: "contract-fixture-no-live-chrome".into(),
        resource_policy: FLASHBROWSE_RESOURCE_POLICY.into(),
        producer_claimed_complete: true,
        status: CaptureStatus::Captured {
            run1_payload: payload.clone(),
            run2_payload: payload,
        },
    }
}

// --------------------------------------------------------------------------- Summaries & Report

#[derive(Clone, Debug, PartialEq)]
pub struct FormatSummary {
    pub format: ObservationFormat,
    pub planned: usize,
    pub accepted: usize,
    pub rejected: usize,
    pub nondeterministic: usize,
    pub failed_or_unavailable: usize,
    pub total_bytes: usize,
    pub total_tokens: usize,
    pub total_four_char_estimate: usize,
    pub total_required_facts_present: usize,
    pub total_required_facts: usize,
    pub total_actionables_addressable: usize,
    pub total_actionables: usize,
    pub total_false_inclusions: usize,
    pub total_forbidden: usize,
    pub all_runs_byte_identical: bool,
}

impl FormatSummary {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "format".into(),
            JsonValue::String(self.format.as_str().into()),
        );
        map.insert("planned".into(), JsonValue::Uint(self.planned as u64));
        map.insert("accepted".into(), JsonValue::Uint(self.accepted as u64));
        map.insert("rejected".into(), JsonValue::Uint(self.rejected as u64));
        map.insert(
            "nondeterministic".into(),
            JsonValue::Uint(self.nondeterministic as u64),
        );
        map.insert(
            "failed_or_unavailable".into(),
            JsonValue::Uint(self.failed_or_unavailable as u64),
        );
        map.insert(
            "total_bytes".into(),
            JsonValue::Uint(self.total_bytes as u64),
        );
        map.insert(
            "tokenizer_id".into(),
            JsonValue::String(TOKENIZER_ID.into()),
        );
        map.insert(
            "total_tokens".into(),
            JsonValue::Uint(self.total_tokens as u64),
        );
        map.insert(
            "total_non_authoritative_four_char_estimate".into(),
            JsonValue::Uint(self.total_four_char_estimate as u64),
        );
        map.insert(
            "required_facts_present".into(),
            JsonValue::Uint(self.total_required_facts_present as u64),
        );
        map.insert(
            "required_facts_total".into(),
            JsonValue::Uint(self.total_required_facts as u64),
        );
        map.insert(
            "fact_recall".into(),
            JsonValue::Float(
                self.total_required_facts_present as f64 / self.total_required_facts.max(1) as f64,
            ),
        );
        map.insert(
            "actionables_addressable".into(),
            JsonValue::Uint(self.total_actionables_addressable as u64),
        );
        map.insert(
            "actionables_total".into(),
            JsonValue::Uint(self.total_actionables as u64),
        );
        map.insert(
            "actionable_recall".into(),
            JsonValue::Float(
                self.total_actionables_addressable as f64 / self.total_actionables.max(1) as f64,
            ),
        );
        map.insert(
            "false_inclusions".into(),
            JsonValue::Uint(self.total_false_inclusions as u64),
        );
        map.insert(
            "forbidden_total".into(),
            JsonValue::Uint(self.total_forbidden as u64),
        );
        map.insert(
            "all_runs_byte_identical".into(),
            JsonValue::Bool(self.all_runs_byte_identical),
        );
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebObservationControlCase {
    pub control_id: String,
    pub category: String,
    pub page_id: String,
    pub format: ObservationFormat,
    pub expected_outcome: WebObservationOutcome,
    pub observed_outcome: WebObservationOutcome,
    pub forged_claim_detected: bool,
    pub passed: bool,
    pub detail: String,
}

impl WebObservationControlCase {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "control_id".into(),
            JsonValue::String(self.control_id.clone()),
        );
        map.insert("category".into(), JsonValue::String(self.category.clone()));
        map.insert("page_id".into(), JsonValue::String(self.page_id.clone()));
        map.insert(
            "format".into(),
            JsonValue::String(self.format.as_str().into()),
        );
        map.insert(
            "expected_outcome".into(),
            JsonValue::String(self.expected_outcome.as_str().into()),
        );
        map.insert(
            "observed_outcome".into(),
            JsonValue::String(self.observed_outcome.as_str().into()),
        );
        map.insert(
            "forged_claim_detected".into(),
            JsonValue::Bool(self.forged_claim_detected),
        );
        map.insert("passed".into(), JsonValue::Bool(self.passed));
        map.insert("detail".into(), JsonValue::String(self.detail.clone()));
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebObservationMutantResult {
    pub mutant: String,
    pub killed: bool,
    pub witness_id: String,
}

impl WebObservationMutantResult {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("mutant".into(), JsonValue::String(self.mutant.clone()));
        map.insert("killed".into(), JsonValue::Bool(self.killed));
        map.insert(
            "witness_id".into(),
            JsonValue::String(self.witness_id.clone()),
        );
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct WebObservationComparisonReport {
    pub schema_version: String,
    pub corpus_id: String,
    pub checker_id: String,
    pub tokenizer_id: String,
    pub execution_mode: String,
    pub live_browser_capture_status: String,
    pub model_execution_status: String,
    pub adoption_decision: String,
    pub passed: bool,
    pub reference_pin: FlashbrowseReferencePin,
    pub pages: Vec<FrozenWebPage>,
    pub fixture_rows: Vec<ObservationCheckResult>,
    pub format_summaries: Vec<FormatSummary>,
    pub controls: Vec<WebObservationControlCase>,
    pub mutants: Vec<WebObservationMutantResult>,
    pub tokenizer_differs_from_four_char_estimate: bool,
    pub receipt_round_trip_verified: bool,
    pub receipt: EvaluationReceipt,
}

impl WebObservationComparisonReport {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "schema_version".into(),
            JsonValue::String(self.schema_version.clone()),
        );
        map.insert(
            "corpus_id".into(),
            JsonValue::String(self.corpus_id.clone()),
        );
        map.insert(
            "checker_id".into(),
            JsonValue::String(self.checker_id.clone()),
        );
        map.insert(
            "tokenizer_id".into(),
            JsonValue::String(self.tokenizer_id.clone()),
        );
        map.insert(
            "execution_mode".into(),
            JsonValue::String(self.execution_mode.clone()),
        );
        map.insert(
            "live_browser_capture_status".into(),
            JsonValue::String(self.live_browser_capture_status.clone()),
        );
        map.insert(
            "model_execution_status".into(),
            JsonValue::String(self.model_execution_status.clone()),
        );
        map.insert(
            "adoption_decision".into(),
            JsonValue::String(self.adoption_decision.clone()),
        );
        map.insert("passed".into(), JsonValue::Bool(self.passed));
        map.insert("reference_pin".into(), self.reference_pin.to_json());
        map.insert(
            "pages".into(),
            JsonValue::Array(self.pages.iter().map(FrozenWebPage::to_json).collect()),
        );
        map.insert(
            "fixture_rows".into(),
            JsonValue::Array(
                self.fixture_rows
                    .iter()
                    .map(ObservationCheckResult::to_json)
                    .collect(),
            ),
        );
        map.insert(
            "format_summaries".into(),
            JsonValue::Array(
                self.format_summaries
                    .iter()
                    .map(FormatSummary::to_json)
                    .collect(),
            ),
        );
        map.insert(
            "controls".into(),
            JsonValue::Array(
                self.controls
                    .iter()
                    .map(WebObservationControlCase::to_json)
                    .collect(),
            ),
        );
        map.insert(
            "mutants".into(),
            JsonValue::Array(
                self.mutants
                    .iter()
                    .map(WebObservationMutantResult::to_json)
                    .collect(),
            ),
        );
        map.insert(
            "tokenizer_differs_from_four_char_estimate".into(),
            JsonValue::Bool(self.tokenizer_differs_from_four_char_estimate),
        );
        map.insert(
            "receipt_round_trip_verified".into(),
            JsonValue::Bool(self.receipt_round_trip_verified),
        );
        map.insert("receipt".into(), self.receipt.to_json());
        JsonValue::Object(map)
    }
}

// --------------------------------------------------------------------------- Main Qualification & Comparison Entrypoint

pub fn compare_web_observation_formats() -> Result<WebObservationComparisonReport, String> {
    let reference_pin = pinned_flashbrowse_reference();
    let pages = frozen_web_page_corpus();

    // 1. Evaluate all 6 frozen pages across all 3 formats (18 deterministic fixture rows).
    let mut fixture_rows = Vec::with_capacity(pages.len() * 3);
    for page in &pages {
        for format in ObservationFormat::all() {
            let cap = build_fixture_capture(page, format);
            fixture_rows.push(check_web_observation(page, &cap));
        }
    }

    // Verify named tokenizer diverges strictly from 4-char heuristic on structured observations.
    let tokenizer_differs_from_four_char_estimate = fixture_rows
        .iter()
        .all(|r| r.tokens.is_some() && r.tokens != r.non_authoritative_four_char_estimate);

    // Build per-format summaries with exact denominators.
    let mut format_summaries = Vec::new();
    for format in ObservationFormat::all() {
        let rows: Vec<&ObservationCheckResult> =
            fixture_rows.iter().filter(|r| r.format == format).collect();
        let mut summary = FormatSummary {
            format,
            planned: rows.len(),
            accepted: 0,
            rejected: 0,
            nondeterministic: 0,
            failed_or_unavailable: 0,
            total_bytes: 0,
            total_tokens: 0,
            total_four_char_estimate: 0,
            total_required_facts_present: 0,
            total_required_facts: 0,
            total_actionables_addressable: 0,
            total_actionables: 0,
            total_false_inclusions: 0,
            total_forbidden: 0,
            all_runs_byte_identical: true,
        };
        for r in rows {
            match r.outcome {
                WebObservationOutcome::Accepted => summary.accepted += 1,
                WebObservationOutcome::RejectedContentIncomplete
                | WebObservationOutcome::RejectedFalseInclusion
                | WebObservationOutcome::RejectedContentAndFalseInclusion => summary.rejected += 1,
                WebObservationOutcome::NondeterministicCapture => summary.nondeterministic += 1,
                _ => summary.failed_or_unavailable += 1,
            }
            if r.byte_identical != Some(true) {
                summary.all_runs_byte_identical = false;
            }
            summary.total_bytes += r.bytes.unwrap_or(0);
            summary.total_tokens += r.tokens.unwrap_or(0);
            summary.total_four_char_estimate += r.non_authoritative_four_char_estimate.unwrap_or(0);
            summary.total_required_facts_present += r.required_facts_present.unwrap_or(0);
            summary.total_required_facts += r.required_facts_total;
            summary.total_actionables_addressable += r.actionables_addressable.unwrap_or(0);
            summary.total_actionables += r.actionables_total;
            summary.total_false_inclusions += r.false_inclusions.unwrap_or(0);
            summary.total_forbidden += r.forbidden_total;
        }
        format_summaries.push(summary);
    }

    // 2. Build 18 explicit adversarial and boundary controls covering all failure modes.
    let mut control_inputs: Vec<(
        String,
        String,
        usize,
        ObservationCapture,
        WebObservationOutcome,
    )> = Vec::new();

    // (1) Dropped table cell (reproducing flashbrowse README's 813 -> 1215 token dropped-cell failure).
    {
        let page = &pages[0];
        let full = build_fixture_flashbrowse_axtree(page);
        let dropped = full.replace("$4,480.00", "");
        control_inputs.push((
            "dropped_table_cell_rejected".into(),
            "content_recall_control".into(),
            0,
            ObservationCapture {
                page_id: page.page_id.clone(),
                format: ObservationFormat::FlashbrowseAxTree,
                capture_source: "adversarial_control".into(),
                html_sha256: page.html_sha256(),
                manifest_sha256: page.manifest_sha256(),
                chrome_pin: "contract-fixture".into(),
                resource_policy: FLASHBROWSE_RESOURCE_POLICY.into(),
                producer_claimed_complete: true,
                status: CaptureStatus::Captured {
                    run1_payload: dropped.clone(),
                    run2_payload: dropped,
                },
            },
            WebObservationOutcome::RejectedContentIncomplete,
        ));
    }

    // (2) Truncated long table row (>120 chars eliding last cell value).
    {
        let page = &pages[0];
        let full = build_fixture_flashbrowse_axtree(page);
        let truncated = full.replace("REVIEW", "REV…");
        control_inputs.push((
            "truncated_long_row_rejected".into(),
            "content_recall_control".into(),
            0,
            ObservationCapture {
                page_id: page.page_id.clone(),
                format: ObservationFormat::FlashbrowseAxTree,
                capture_source: "adversarial_control".into(),
                html_sha256: page.html_sha256(),
                manifest_sha256: page.manifest_sha256(),
                chrome_pin: "contract-fixture".into(),
                resource_policy: FLASHBROWSE_RESOURCE_POLICY.into(),
                producer_claimed_complete: true,
                status: CaptureStatus::Captured {
                    run1_payload: truncated.clone(),
                    run2_payload: truncated,
                },
            },
            WebObservationOutcome::RejectedContentIncomplete,
        ));
    }

    // (3) Raw HTML leaks display:none / visibility:hidden / aria-hidden forbidden payloads.
    {
        let page = &pages[4];
        control_inputs.push((
            "raw_html_forbidden_hidden_content_rejected".into(),
            "false_inclusion_control".into(),
            4,
            build_fixture_capture(page, ObservationFormat::RawHtml),
            WebObservationOutcome::RejectedContentAndFalseInclusion,
        ));
    }

    // (4) Compressed axtree leaks aria-hidden decoy hint.
    {
        let page = &pages[1];
        let mut leaked = build_fixture_flashbrowse_axtree(page);
        leaked.push_str("Text: DECOY_ARIA_HIDDEN_HINT_404\n");
        control_inputs.push((
            "aria_hidden_leaked_into_axtree_rejected".into(),
            "false_inclusion_control".into(),
            1,
            ObservationCapture {
                page_id: page.page_id.clone(),
                format: ObservationFormat::FlashbrowseAxTree,
                capture_source: "adversarial_control".into(),
                html_sha256: page.html_sha256(),
                manifest_sha256: page.manifest_sha256(),
                chrome_pin: "contract-fixture".into(),
                resource_policy: FLASHBROWSE_RESOURCE_POLICY.into(),
                producer_claimed_complete: true,
                status: CaptureStatus::Captured {
                    run1_payload: leaked.clone(),
                    run2_payload: leaked,
                },
            },
            WebObservationOutcome::RejectedFalseInclusion,
        ));
    }

    // (5) Modal capture leaks inert background token.
    {
        let page = &pages[3];
        let mut leaked = build_fixture_flashbrowse_axtree(page);
        leaked.push_str("Text: INERT_BACKGROUND_TOKEN_883\n");
        control_inputs.push((
            "inert_modal_background_leaked_rejected".into(),
            "false_inclusion_control".into(),
            3,
            ObservationCapture {
                page_id: page.page_id.clone(),
                format: ObservationFormat::FlashbrowseAxTree,
                capture_source: "adversarial_control".into(),
                html_sha256: page.html_sha256(),
                manifest_sha256: page.manifest_sha256(),
                chrome_pin: "contract-fixture".into(),
                resource_policy: FLASHBROWSE_RESOURCE_POLICY.into(),
                producer_claimed_complete: true,
                status: CaptureStatus::Captured {
                    run1_payload: leaked.clone(),
                    run2_payload: leaked,
                },
            },
            WebObservationOutcome::RejectedFalseInclusion,
        ));
    }

    // (6) Actionable element rendered as plain text without an emitted action ID.
    {
        let page = &pages[2];
        let broken = build_fixture_flashbrowse_axtree(page)
            .replace("[2] Link: \"Webhooks\"", "Text: Webhooks");
        control_inputs.push((
            "unaddressable_action_missing_id_rejected".into(),
            "addressability_control".into(),
            2,
            ObservationCapture {
                page_id: page.page_id.clone(),
                format: ObservationFormat::FlashbrowseAxTree,
                capture_source: "adversarial_control".into(),
                html_sha256: page.html_sha256(),
                manifest_sha256: page.manifest_sha256(),
                chrome_pin: "contract-fixture".into(),
                resource_policy: FLASHBROWSE_RESOURCE_POLICY.into(),
                producer_claimed_complete: true,
                status: CaptureStatus::Captured {
                    run1_payload: broken.clone(),
                    run2_payload: broken,
                },
            },
            WebObservationOutcome::RejectedContentIncomplete,
        ));
    }

    // (7) Duplicate emitted action ID across two controls.
    {
        let page = &pages[2];
        let dup = build_fixture_flashbrowse_axtree(page)
            .replace("[2] Link: \"Webhooks\"", "[1] Link: \"Webhooks\"");
        control_inputs.push((
            "duplicate_emitted_action_id_rejected".into(),
            "addressability_control".into(),
            2,
            ObservationCapture {
                page_id: page.page_id.clone(),
                format: ObservationFormat::FlashbrowseAxTree,
                capture_source: "adversarial_control".into(),
                html_sha256: page.html_sha256(),
                manifest_sha256: page.manifest_sha256(),
                chrome_pin: "contract-fixture".into(),
                resource_policy: FLASHBROWSE_RESOURCE_POLICY.into(),
                producer_claimed_complete: true,
                status: CaptureStatus::Captured {
                    run1_payload: dup.clone(),
                    run2_payload: dup,
                },
            },
            WebObservationOutcome::RejectedContentIncomplete,
        ));
    }

    // (8) Wrong role emitted for an actionable button.
    {
        let page = &pages[3];
        let wrong_role = build_fixture_flashbrowse_axtree(page).replace(
            "[2] Button: \"Confirm Delete\"",
            "[2] Link: \"Confirm Delete\"",
        );
        control_inputs.push((
            "wrong_role_for_emitted_id_rejected".into(),
            "addressability_control".into(),
            3,
            ObservationCapture {
                page_id: page.page_id.clone(),
                format: ObservationFormat::FlashbrowseAxTree,
                capture_source: "adversarial_control".into(),
                html_sha256: page.html_sha256(),
                manifest_sha256: page.manifest_sha256(),
                chrome_pin: "contract-fixture".into(),
                resource_policy: FLASHBROWSE_RESOURCE_POLICY.into(),
                producer_claimed_complete: true,
                status: CaptureStatus::Captured {
                    run1_payload: wrong_role.clone(),
                    run2_payload: wrong_role,
                },
            },
            WebObservationOutcome::RejectedContentIncomplete,
        ));
    }

    // (9) Outer-only capture omits same-origin iframe content and button.
    {
        let page = &pages[5];
        let outer_only = format!(
            "Title: {}\nURL: {}\n---\nText: Embedded Billing Portal\n[1] Button: \"Return to Dashboard\"\n",
            page.title, page.url
        );
        control_inputs.push((
            "iframe_content_missing_in_outer_only_capture_rejected".into(),
            "iframe_boundary_control".into(),
            5,
            ObservationCapture {
                page_id: page.page_id.clone(),
                format: ObservationFormat::FlashbrowseAxTree,
                capture_source: "adversarial_control".into(),
                html_sha256: page.html_sha256(),
                manifest_sha256: page.manifest_sha256(),
                chrome_pin: "contract-fixture".into(),
                resource_policy: FLASHBROWSE_RESOURCE_POLICY.into(),
                producer_claimed_complete: true,
                status: CaptureStatus::Captured {
                    run1_payload: outer_only.clone(),
                    run2_payload: outer_only,
                },
            },
            WebObservationOutcome::RejectedContentIncomplete,
        ));
    }

    // (10) CDP AXTree places required fact ONLY inside an `ignored: true` node.
    {
        let page = &pages[4];
        let nodes = vec![
            cdp_node(
                1,
                false,
                "RootWebArea",
                Some(&page.title),
                None,
                &[2, 3, 4, 5],
            ),
            cdp_node(
                2,
                true,
                "StaticText",
                Some("Release Status: Green"),
                None,
                &[],
            ),
            cdp_node(
                3,
                false,
                "StaticText",
                Some("Skip to status table"),
                None,
                &[],
            ),
            cdp_node(
                4,
                false,
                "link",
                Some("Skip to status table"),
                Some(201),
                &[],
            ),
            cdp_node(5, false, "button", Some("Refresh Status"), Some(202), &[]),
        ];
        let mut root = BTreeMap::new();
        root.insert("nodes".into(), JsonValue::Array(nodes));
        let payload = to_canonical_string(&JsonValue::Object(root));
        control_inputs.push((
            "ignored_cdp_node_cannot_satisfy_required_fact".into(),
            "cdp_semantics_control".into(),
            4,
            ObservationCapture {
                page_id: page.page_id.clone(),
                format: ObservationFormat::CdpFullAxTree,
                capture_source: "adversarial_control".into(),
                html_sha256: page.html_sha256(),
                manifest_sha256: page.manifest_sha256(),
                chrome_pin: "contract-fixture".into(),
                resource_policy: FLASHBROWSE_RESOURCE_POLICY.into(),
                producer_claimed_complete: true,
                status: CaptureStatus::Captured {
                    run1_payload: payload.clone(),
                    run2_payload: payload,
                },
            },
            WebObservationOutcome::RejectedContentIncomplete,
        ));
    }

    // (11) Two-run nondeterministic capture (run1 != run2) flagged BEFORE comparison.
    {
        let page = &pages[1];
        let run1 = build_fixture_flashbrowse_axtree(page);
        let run2 = run1.replace("[5] Button:", "[9] Button:");
        control_inputs.push((
            "nondeterministic_two_run_capture_unverified".into(),
            "repeatability_control".into(),
            1,
            ObservationCapture {
                page_id: page.page_id.clone(),
                format: ObservationFormat::FlashbrowseAxTree,
                capture_source: "adversarial_control".into(),
                html_sha256: page.html_sha256(),
                manifest_sha256: page.manifest_sha256(),
                chrome_pin: "contract-fixture".into(),
                resource_policy: FLASHBROWSE_RESOURCE_POLICY.into(),
                producer_claimed_complete: true,
                status: CaptureStatus::Captured {
                    run1_payload: run1,
                    run2_payload: run2,
                },
            },
            WebObservationOutcome::NondeterministicCapture,
        ));
    }

    // (12) Capture build failure is retained as a complete result for that row.
    {
        let page = &pages[0];
        control_inputs.push((
            "capture_build_failed_is_complete_row".into(),
            "failure_accounting_control".into(),
            0,
            ObservationCapture {
                page_id: page.page_id.clone(),
                format: ObservationFormat::FlashbrowseAxTree,
                capture_source: "failure_control".into(),
                html_sha256: page.html_sha256(),
                manifest_sha256: page.manifest_sha256(),
                chrome_pin: "pinned-chrome-absent".into(),
                resource_policy: FLASHBROWSE_RESOURCE_POLICY.into(),
                producer_claimed_complete: false,
                status: CaptureStatus::BuildFailed {
                    diagnostic: "flashbrowse crate build exited non-zero under pinned offline lock"
                        .into(),
                },
            },
            WebObservationOutcome::CaptureBuildFailed,
        ));
    }

    // (13) Capture launch failure is retained as a complete result for that row.
    {
        let page = &pages[0];
        control_inputs.push((
            "capture_launch_failed_is_complete_row".into(),
            "failure_accounting_control".into(),
            0,
            ObservationCapture {
                page_id: page.page_id.clone(),
                format: ObservationFormat::CdpFullAxTree,
                capture_source: "failure_control".into(),
                html_sha256: page.html_sha256(),
                manifest_sha256: page.manifest_sha256(),
                chrome_pin: "pinned-chrome-absent".into(),
                resource_policy: FLASHBROWSE_RESOURCE_POLICY.into(),
                producer_claimed_complete: false,
                status: CaptureStatus::LaunchFailed {
                    diagnostic: "headless Chrome exited immediately during CDP WebSocket handshake"
                        .into(),
                },
            },
            WebObservationOutcome::CaptureLaunchFailed,
        ));
    }

    // (14) Capture timeout preserved cleanly.
    {
        let page = &pages[5];
        control_inputs.push((
            "capture_timed_out_preserved".into(),
            "failure_accounting_control".into(),
            5,
            ObservationCapture {
                page_id: page.page_id.clone(),
                format: ObservationFormat::FlashbrowseAxTree,
                capture_source: "failure_control".into(),
                html_sha256: page.html_sha256(),
                manifest_sha256: page.manifest_sha256(),
                chrome_pin: "pinned-chrome-absent".into(),
                resource_policy: FLASHBROWSE_RESOURCE_POLICY.into(),
                producer_claimed_complete: false,
                status: CaptureStatus::TimedOut { timeout_ms: 10_000 },
            },
            WebObservationOutcome::TimedOut,
        ));
    }

    // (15) Capture cancellation preserved cleanly.
    {
        let page = &pages[2];
        control_inputs.push((
            "capture_cancelled_preserved".into(),
            "failure_accounting_control".into(),
            2,
            ObservationCapture {
                page_id: page.page_id.clone(),
                format: ObservationFormat::RawHtml,
                capture_source: "failure_control".into(),
                html_sha256: page.html_sha256(),
                manifest_sha256: page.manifest_sha256(),
                chrome_pin: "pinned-chrome-absent".into(),
                resource_policy: FLASHBROWSE_RESOURCE_POLICY.into(),
                producer_claimed_complete: false,
                status: CaptureStatus::Cancelled {
                    reason: "operator cancelled localhost capture harness".into(),
                },
            },
            WebObservationOutcome::Cancelled,
        ));
    }

    // (16) Unavailable live browser / flashbrowse runtime never collapses to Accepted or 0.
    {
        let page = &pages[0];
        control_inputs.push((
            "unavailable_live_browser_runtime_unknown".into(),
            "runtime_boundary_control".into(),
            0,
            ObservationCapture {
                page_id: page.page_id.clone(),
                format: ObservationFormat::FlashbrowseAxTree,
                capture_source: EXECUTION_MODE_UNAVAILABLE_RUNTIME.into(),
                html_sha256: page.html_sha256(),
                manifest_sha256: page.manifest_sha256(),
                chrome_pin: "unavailable_external_runtime".into(),
                resource_policy: FLASHBROWSE_RESOURCE_POLICY.into(),
                producer_claimed_complete: false,
                status: CaptureStatus::UnavailableExternalRuntime {
                    diagnostic: "pinned flashbrowse binary and managed localhost Chrome capture are unavailable in pure-Rust bounded_contract_harness".into(),
                },
            },
            WebObservationOutcome::UnavailableExternalRuntime,
        ));
    }

    // (17) Tampered manifest SHA-256 rejected as Invalid.
    {
        let page = &pages[1];
        let mut tampered = build_fixture_capture(page, ObservationFormat::FlashbrowseAxTree);
        tampered.capture_source = "adversarial_control".into();
        tampered.manifest_sha256 = "0".repeat(64);
        control_inputs.push((
            "tampered_manifest_digest_invalid".into(),
            "integrity_control".into(),
            1,
            tampered,
            WebObservationOutcome::Invalid,
        ));
    }

    // (18) Malformed CDP JSON rejected as Invalid.
    {
        let page = &pages[3];
        control_inputs.push((
            "malformed_cdp_json_invalid".into(),
            "integrity_control".into(),
            3,
            ObservationCapture {
                page_id: page.page_id.clone(),
                format: ObservationFormat::CdpFullAxTree,
                capture_source: "adversarial_control".into(),
                html_sha256: page.html_sha256(),
                manifest_sha256: page.manifest_sha256(),
                chrome_pin: "contract-fixture".into(),
                resource_policy: FLASHBROWSE_RESOURCE_POLICY.into(),
                producer_claimed_complete: true,
                status: CaptureStatus::Captured {
                    run1_payload: "{\"nodes\": [unterminated".into(),
                    run2_payload: "{\"nodes\": [unterminated".into(),
                },
            },
            WebObservationOutcome::Invalid,
        ));
    }

    let mut controls = Vec::with_capacity(control_inputs.len());
    let mut receipt_counts = OutcomeCounts::new(fixture_rows.len() + control_inputs.len());
    for row in &fixture_rows {
        receipt_counts.record(row.outcome.to_receipt_outcome_kind());
    }

    for (control_id, category, page_idx, capture, expected) in &control_inputs {
        let verdict = check_web_observation(&pages[*page_idx], capture);
        let passed = verdict.outcome == *expected;
        receipt_counts.record(verdict.outcome.to_receipt_outcome_kind());
        controls.push(WebObservationControlCase {
            control_id: control_id.clone(),
            category: category.clone(),
            page_id: pages[*page_idx].page_id.clone(),
            format: capture.format,
            expected_outcome: *expected,
            observed_outcome: verdict.outcome,
            forged_claim_detected: verdict.forged_claim_detected,
            passed,
            detail: verdict.detail,
        });
    }
    receipt_counts.validate_denominator()?;

    // 3. Kill all 9 planted checker mutants against the adversarial control suite.
    let mut mutants = Vec::new();
    for mutant in WebObservationMutant::all() {
        let mut witness_id = String::new();
        for (control_id, _, page_idx, capture, expected) in &control_inputs {
            let m_verdict = check_web_observation_with_mutant(&pages[*page_idx], capture, mutant);
            if m_verdict.outcome != *expected {
                witness_id = control_id.clone();
                break;
            }
        }
        mutants.push(WebObservationMutantResult {
            mutant: mutant.as_str().into(),
            killed: !witness_id.is_empty(),
            witness_id,
        });
    }

    // 4. Construct lossless environment-lab.receipt.v2 receipt.
    let corpus_digest = sha256_hex(
        to_canonical_string(&JsonValue::Array(
            pages.iter().map(FrozenWebPage::to_json).collect(),
        ))
        .as_bytes(),
    );
    let receipt = EvaluationReceipt {
        schema_version: RECEIPT_SCHEMA_VERSION.into(),
        task_id: WEB_OBS_CORPUS_ID.into(),
        environment_id: "web-observation-contract-harness-v1".into(),
        checker_id: WEB_OBS_CHECKER_ID.into(),
        task_generation: 1,
        attempt_id: "web-observation-format-comparison-v1".into(),
        candidate_id: "raw-html-vs-cdp-axtree-vs-flashbrowse-axtree".into(),
        input_sha256: corpus_digest,
        producer_revision: RevisionPin {
            repo: FLASHBROWSE_REPO.into(),
            commit: FLASHBROWSE_COMMIT.into(),
            artifact_sha256: None,
        },
        consumer_revision: RevisionPin {
            repo: ENVLAB_REPO.into(),
            commit: format!("pkg-v{}", env!("CARGO_PKG_VERSION")),
            artifact_sha256: Some(sha256_hex(WEB_OBS_CHECKER_ID.as_bytes())),
        },
        observation_action_schema: ObservationActionSchema {
            schema_id: "web-page-observation-obs-act.v1".into(),
            visible_observations: vec![
                "raw_html_document".into(),
                "cdp_full_accessibility_tree_json".into(),
                "flashbrowse_compressed_axtree_text".into(),
            ],
            action_surface: vec![
                "emitted_action_id_addressing_model_free_only".into(),
            ],
            hidden_from_agent: vec![
                "hand_written_page_manifest_required_facts".into(),
                "hand_written_page_manifest_required_actionables".into(),
                "hand_written_page_manifest_forbidden_contents".into(),
            ],
        },
        effective_limits: EffectiveLimits {
            timeout_ms: 10_000,
            budget: 18,
            max_events: 4_096,
            max_depth: 16,
            max_payload_bytes: 1_048_576,
        },
        acceptance_contract: AcceptanceContract {
            contract_id: "web-observation-content-contract-v1".into(),
            version: 1,
            predicate: "exact page/html/manifest SHA-256 binding, 2-run byte-identity verified before comparison, fixed named tokenizer (envlab-wordpunct-v1) size reporting, 100% required-fact recall, 100% unique emitted-ID actionable addressability, 0 forbidden-content false inclusions, capture build/launch/unavailable failures preserved in 8-state taxonomy".into(),
            trust_boundary: TrustBoundary::PureSameProcess,
            untrusted_producer_claims: vec![
                "capture.producer_claimed_complete".into(),
                "unverified_flashbrowse_x_and_readme_token_claims".into(),
            ],
        },
        outcome_counts: receipt_counts,
    };

    let receipt_round_trip_verified =
        EvaluationReceipt::from_json(&receipt.to_json()).as_ref() == Ok(&receipt);

    let passed = controls.iter().all(|c| c.passed)
        && mutants.iter().all(|m| m.killed)
        && tokenizer_differs_from_four_char_estimate
        && !reference_pin.copied_compressor_code
        && !reference_pin.author_claims_gating
        && receipt_round_trip_verified;

    Ok(WebObservationComparisonReport {
        schema_version: WEB_OBS_SCHEMA_VERSION.into(),
        corpus_id: WEB_OBS_CORPUS_ID.into(),
        checker_id: WEB_OBS_CHECKER_ID.into(),
        tokenizer_id: TOKENIZER_ID.into(),
        execution_mode: EXECUTION_MODE_CONTRACT_HARNESS.into(),
        live_browser_capture_status: EXECUTION_MODE_UNAVAILABLE_RUNTIME.into(),
        model_execution_status: MODEL_EXECUTION_STATUS.into(),
        adoption_decision: ADOPTION_DECISION_NONE.into(),
        passed,
        reference_pin,
        pages,
        fixture_rows,
        format_summaries,
        controls,
        mutants,
        tokenizer_differs_from_four_char_estimate,
        receipt_round_trip_verified,
        receipt,
    })
}

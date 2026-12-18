#![forbid(unsafe_code)]

//! Automated Nested-Indentation Prompt Hygiene Linter (`prompt_lint`).
//!
//! Codifies the Wave X7 specification-hygiene discovery (`zchk_v3_thermal_storage_dispatch`
//! 6/8 false consensus caused by stripped zero-indent nested bullets vs 8/8 accuracy on
//! properly indented `zchk_v3_orbital_power_bus_dispatch` and `v4`/`v5` lockboxes).
//!
//! Pure Rust core, zero external dependencies, `#![forbid(unsafe_code)]`.
//! Inspects individual lockbox prompt specs (`lint_prompt_spec`) or entire serialized
//! `public_tasks.json` lockbox packs (`lint_lockbox_pack`) for:
//! - stripped zero-indent or `< 2`-space indented block bodies under multi-line
//!   `If:` / `Else if:` / `Else:` / `Repeat:` / `For:` / `While:` bullet headers without
//!   explicit scope delimiters (`{ ... }` or `End if` / `End loop`),
//! - flat nested control-flow headers (`- Else:` followed at `<=` indent by `- If ...:`),
//! - ambiguous branch alignment (orphan `Else:` / `Else if:` or duplicate `Else:` at the
//!   same indentation level without an intervening indented scope),
//! - ambiguous trailing clauses after flat nested conditionals inside loops (where loop-tail
//!   updates vs inner-branch updates cannot be disambiguated from prompt syntax),
//! - raw tab indentation in bulleted rule specs.

use crate::json::{parse_bounded_bytes, JsonValue, ParseLimits};
use std::collections::BTreeMap;
use std::fmt::Write as FmtWrite;

pub const PROMPT_LINT_REPORT_SCHEMA: &str = "environment-lab.prompt-lint-report.v1";
pub const MIN_INDENT_STEP: usize = 2;
const MAX_EXCERPT_CHARS: usize = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PromptLintSeverity {
    Error,
    Warning,
}

impl PromptLintSeverity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PromptLintCode {
    UnindentedBlockBody,
    InsufficientIndentStep,
    FlatNestedControlFlow,
    AmbiguousBranchAlignment,
    AmbiguousTrailingClause,
    TabIndentation,
}

impl PromptLintCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::UnindentedBlockBody => "unindented_block_body",
            Self::InsufficientIndentStep => "insufficient_indent_step",
            Self::FlatNestedControlFlow => "flat_nested_control_flow",
            Self::AmbiguousBranchAlignment => "ambiguous_branch_alignment",
            Self::AmbiguousTrailingClause => "ambiguous_trailing_clause",
            Self::TabIndentation => "tab_indentation",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptLintFinding {
    pub code: PromptLintCode,
    pub severity: PromptLintSeverity,
    pub line_number: usize,
    pub header_line_number: Option<usize>,
    pub header_indent: usize,
    pub observed_indent: usize,
    pub message: String,
    pub line_excerpt: String,
}

impl PromptLintFinding {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("code".into(), JsonValue::String(self.code.as_str().into()));
        map.insert(
            "severity".into(),
            JsonValue::String(self.severity.as_str().into()),
        );
        map.insert(
            "line_number".into(),
            JsonValue::Uint(self.line_number as u64),
        );
        map.insert(
            "header_line_number".into(),
            match self.header_line_number {
                Some(n) => JsonValue::Uint(n as u64),
                None => JsonValue::Null,
            },
        );
        map.insert(
            "header_indent".into(),
            JsonValue::Uint(self.header_indent as u64),
        );
        map.insert(
            "observed_indent".into(),
            JsonValue::Uint(self.observed_indent as u64),
        );
        map.insert("message".into(), JsonValue::String(self.message.clone()));
        map.insert(
            "line_excerpt".into(),
            JsonValue::String(self.line_excerpt.clone()),
        );
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptLintResult {
    pub task_id: String,
    pub clean: bool,
    pub block_headers_checked: usize,
    pub max_nesting_indent: usize,
    pub findings: Vec<PromptLintFinding>,
}

impl PromptLintResult {
    pub fn has_code(&self, code: PromptLintCode) -> bool {
        self.findings.iter().any(|f| f.code == code)
    }

    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert("task_id".into(), JsonValue::String(self.task_id.clone()));
        map.insert("clean".into(), JsonValue::Bool(self.clean));
        map.insert(
            "block_headers_checked".into(),
            JsonValue::Uint(self.block_headers_checked as u64),
        );
        map.insert(
            "max_nesting_indent".into(),
            JsonValue::Uint(self.max_nesting_indent as u64),
        );
        map.insert(
            "finding_count".into(),
            JsonValue::Uint(self.findings.len() as u64),
        );
        map.insert(
            "findings".into(),
            JsonValue::Array(
                self.findings
                    .iter()
                    .map(PromptLintFinding::to_json)
                    .collect(),
            ),
        );
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LockboxPromptLintReport {
    pub schema_version: String,
    pub lockbox_id: String,
    pub total_tasks: usize,
    pub clean_tasks: usize,
    pub flagged_tasks: usize,
    pub total_findings: usize,
    pub findings_by_code: BTreeMap<String, usize>,
    pub passed: bool,
    pub tasks: Vec<PromptLintResult>,
}

impl LockboxPromptLintReport {
    pub fn to_json(&self) -> JsonValue {
        let mut by_code = BTreeMap::new();
        for (k, &v) in &self.findings_by_code {
            by_code.insert(k.clone(), JsonValue::Uint(v as u64));
        }

        let mut map = BTreeMap::new();
        map.insert(
            "schema_version".into(),
            JsonValue::String(self.schema_version.clone()),
        );
        map.insert(
            "lockbox_id".into(),
            JsonValue::String(self.lockbox_id.clone()),
        );
        map.insert("passed".into(), JsonValue::Bool(self.passed));
        map.insert(
            "total_tasks".into(),
            JsonValue::Uint(self.total_tasks as u64),
        );
        map.insert(
            "clean_tasks".into(),
            JsonValue::Uint(self.clean_tasks as u64),
        );
        map.insert(
            "flagged_tasks".into(),
            JsonValue::Uint(self.flagged_tasks as u64),
        );
        map.insert(
            "total_findings".into(),
            JsonValue::Uint(self.total_findings as u64),
        );
        map.insert("findings_by_code".into(), JsonValue::Object(by_code));
        map.insert(
            "tasks".into(),
            JsonValue::Array(self.tasks.iter().map(PromptLintResult::to_json).collect()),
        );
        JsonValue::Object(map)
    }

    pub fn to_summary_markdown(&self) -> String {
        let mut out = String::new();
        let status = if self.passed { "PASS" } else { "FLAGGED" };
        let _ = writeln!(out, "# Prompt Hygiene Lint Report: `{}`", self.lockbox_id);
        let _ = writeln!(out);
        let _ = writeln!(out, "- Verdict: **{status}**");
        let _ = writeln!(
            out,
            "- Clean tasks: `{}/{}`",
            self.clean_tasks, self.total_tasks
        );
        let _ = writeln!(
            out,
            "- Flagged tasks: `{}/{}`",
            self.flagged_tasks, self.total_tasks
        );
        let _ = writeln!(out, "- Total findings: `{}`", self.total_findings);
        if !self.findings_by_code.is_empty() {
            let _ = writeln!(out, "- Findings by code:");
            for (code, count) in &self.findings_by_code {
                let _ = writeln!(out, "  - `{code}`: `{count}`");
            }
        }
        let flagged: Vec<&PromptLintResult> = self.tasks.iter().filter(|t| !t.clean).collect();
        if !flagged.is_empty() {
            let _ = writeln!(out);
            let _ = writeln!(out, "## Flagged Tasks");
            for task in flagged {
                let codes: Vec<&str> = task.findings.iter().map(|f| f.code.as_str()).collect();
                let _ = writeln!(
                    out,
                    "- `{}` ({} findings: {})",
                    task.task_id,
                    task.findings.len(),
                    codes.join(", ")
                );
            }
        }
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BlockHeaderKind {
    If,
    ElseIf,
    Else,
    Loop,
}

#[derive(Clone, Debug)]
struct ParsedLine<'a> {
    line_number: usize,
    raw: &'a str,
    indent: usize,
    has_leading_tab: bool,
    is_bullet: bool,
    content: &'a str,
}

fn parse_line(idx: usize, raw: &str) -> ParsedLine<'_> {
    let mut indent = 0usize;
    let mut has_leading_tab = false;
    let mut byte_offset = 0usize;
    for ch in raw.chars() {
        match ch {
            ' ' => {
                indent += 1;
                byte_offset += 1;
            }
            '\t' => {
                has_leading_tab = true;
                indent += 2;
                byte_offset += 1;
            }
            _ => break,
        }
    }
    let rest = &raw[byte_offset..];
    if let Some(after) = rest.strip_prefix("- ").or_else(|| rest.strip_prefix("* ")) {
        ParsedLine {
            line_number: idx + 1,
            raw,
            indent,
            has_leading_tab,
            is_bullet: true,
            content: after.trim(),
        }
    } else {
        ParsedLine {
            line_number: idx + 1,
            raw,
            indent,
            has_leading_tab,
            is_bullet: false,
            content: rest.trim(),
        }
    }
}

fn truncate_excerpt(s: &str) -> String {
    let trimmed = s.trim_end();
    if trimmed.chars().count() <= MAX_EXCERPT_CHARS {
        trimmed.to_string()
    } else {
        let mut out: String = trimmed.chars().take(MAX_EXCERPT_CHARS - 3).collect();
        out.push_str("...");
        out
    }
}

fn has_explicit_open_brace(content: &str) -> bool {
    let trimmed = content.trim_end();
    trimmed.ends_with('{')
}

fn is_explicit_scope_closer(content: &str) -> bool {
    let low = content.trim().to_ascii_lowercase();
    low == "}"
        || low.starts_with("} ")
        || low == "end if"
        || low == "endif"
        || low == "end loop"
        || low == "end repeat"
        || low == "end for"
        || low == "end while"
        || low == "end"
}

fn classify_multiline_block_header(content: &str) -> Option<BlockHeaderKind> {
    let trimmed = content.trim();
    if !trimmed.ends_with(':') {
        return None;
    }
    let low = trimmed.to_ascii_lowercase();
    if low.starts_with("if ") {
        Some(BlockHeaderKind::If)
    } else if low.starts_with("else if ") || low.starts_with("elif ") {
        Some(BlockHeaderKind::ElseIf)
    } else if low == "else:" {
        Some(BlockHeaderKind::Else)
    } else if low.starts_with("repeat ") || low.starts_with("for ") || low.starts_with("while ") {
        Some(BlockHeaderKind::Loop)
    } else {
        None
    }
}

fn is_section_boundary(line: &ParsedLine<'_>) -> bool {
    if line.is_bullet || line.content.is_empty() {
        return false;
    }
    let low = line.content.to_ascii_lowercase();
    low.starts_with("after all steps")
        || low.starts_with("after the loop")
        || low.starts_with("target query:")
        || low.starts_with("return ")
        || low.starts_with("rule:")
        || low.starts_with("public check")
}

fn is_nonbullet_loop_header(line: &ParsedLine<'_>) -> bool {
    if line.is_bullet || !line.content.ends_with(':') {
        return false;
    }
    let low = line.content.to_ascii_lowercase();
    low.starts_with("repeat ") || low.starts_with("for ") || low.starts_with("while ")
}

fn next_nonempty_index(lines: &[ParsedLine<'_>], start: usize) -> Option<usize> {
    ((start + 1)..lines.len()).find(|&j| !lines[j].content.is_empty())
}

fn has_explicit_delimiter_for_block(lines: &[ParsedLine<'_>], header_idx: usize) -> bool {
    let header = &lines[header_idx];
    if has_explicit_open_brace(header.content) {
        return true;
    }
    if let Some(next_idx) = next_nonempty_index(lines, header_idx) {
        if lines[next_idx].content == "{" {
            return true;
        }
    }
    for candidate in &lines[(header_idx + 1)..] {
        if candidate.content.is_empty() {
            continue;
        }
        if is_section_boundary(candidate) {
            break;
        }
        if is_explicit_scope_closer(candidate.content) {
            return true;
        }
    }
    false
}

/// Inspect a single lockbox prompt specification for stripped nested-indentation
/// ambiguity and scope-delimiter hygiene.
pub fn lint_prompt_spec(task_id: &str, prompt: &str) -> PromptLintResult {
    let lines: Vec<ParsedLine<'_>> = prompt
        .lines()
        .enumerate()
        .map(|(i, raw)| parse_line(i, raw))
        .collect();

    let mut findings: Vec<PromptLintFinding> = Vec::new();
    let mut block_headers_checked = 0usize;
    let mut max_nesting_indent = 0usize;

    // Tracks open `(indent, else_seen)` frames for `If` / `Else if` / `Else` chains.
    let mut if_stack: Vec<(usize, bool)> = Vec::new();
    let mut in_loop = false;
    let mut flat_nested_seen_in_loop = false;
    let mut last_flat_else_line: Option<(usize, usize)> = None; // (line_number, indent)
    let mut flat_clauses_after_else: Vec<(usize, usize, String)> = Vec::new();
    let mut prev_multiline_header: Option<(usize, usize, BlockHeaderKind)> = None;

    let flush_ambiguous_trailing =
        |in_loop_flag: bool,
         flat_nested: bool,
         last_else: Option<(usize, usize)>,
         trailing: &[(usize, usize, String)],
         findings: &mut Vec<PromptLintFinding>| {
            if in_loop_flag && flat_nested {
                if let (Some((else_ln, else_indent)), Some((last_ln, last_indent, excerpt))) =
                    (last_else, trailing.last())
                {
                    if trailing.len() >= 2 {
                        findings.push(PromptLintFinding {
                        code: PromptLintCode::AmbiguousTrailingClause,
                        severity: PromptLintSeverity::Error,
                        line_number: *last_ln,
                        header_line_number: Some(else_ln),
                        header_indent: else_indent,
                        observed_indent: *last_indent,
                        message: format!(
                            "trailing flat bullet after unindented nested `Else:` (line {else_ln}) cannot be disambiguated between inner branch body and unconditional loop tail"
                        ),
                        line_excerpt: excerpt.clone(),
                    });
                    }
                }
            }
        };

    for (idx, line) in lines.iter().enumerate() {
        if line.content.is_empty() {
            continue;
        }

        if line.is_bullet && line.has_leading_tab {
            findings.push(PromptLintFinding {
                code: PromptLintCode::TabIndentation,
                severity: PromptLintSeverity::Error,
                line_number: line.line_number,
                header_line_number: None,
                header_indent: 0,
                observed_indent: line.indent,
                message: "bullet indentation uses raw tab characters; use explicit >= 2-space ASCII indentation".into(),
                line_excerpt: truncate_excerpt(line.raw),
            });
        }

        if !line.is_bullet {
            if is_nonbullet_loop_header(line) {
                flush_ambiguous_trailing(
                    in_loop,
                    flat_nested_seen_in_loop,
                    last_flat_else_line,
                    &flat_clauses_after_else,
                    &mut findings,
                );
                in_loop = true;
                flat_nested_seen_in_loop = false;
                last_flat_else_line = None;
                flat_clauses_after_else.clear();
                if_stack.clear();
                prev_multiline_header = None;
            } else if is_section_boundary(line) {
                flush_ambiguous_trailing(
                    in_loop,
                    flat_nested_seen_in_loop,
                    last_flat_else_line,
                    &flat_clauses_after_else,
                    &mut findings,
                );
                in_loop = false;
                flat_nested_seen_in_loop = false;
                last_flat_else_line = None;
                flat_clauses_after_else.clear();
                if_stack.clear();
                prev_multiline_header = None;
            } else if is_explicit_scope_closer(line.content) {
                if_stack.pop();
                prev_multiline_header = None;
            }
            continue;
        }

        max_nesting_indent = max_nesting_indent.max(line.indent);

        if is_explicit_scope_closer(line.content) {
            if_stack.pop();
            prev_multiline_header = None;
            continue;
        }

        let header_kind = classify_multiline_block_header(line.content);

        // Update if/else branch alignment stack.
        match header_kind {
            Some(BlockHeaderKind::If) => {
                let immediately_under_flat_parent = prev_multiline_header
                    .is_some_and(|(_, parent_indent, _)| line.indent <= parent_indent);
                while let Some(&(top_indent, _)) = if_stack.last() {
                    if top_indent > line.indent {
                        if_stack.pop();
                    } else {
                        break;
                    }
                }
                if !immediately_under_flat_parent
                    && if_stack
                        .last()
                        .is_some_and(|&(top_indent, _)| top_indent == line.indent)
                {
                    if_stack.pop();
                }
                if_stack.push((line.indent, false));
            }
            Some(BlockHeaderKind::ElseIf) => {
                while let Some(&(top_indent, _)) = if_stack.last() {
                    if top_indent > line.indent {
                        if_stack.pop();
                    } else {
                        break;
                    }
                }
                match if_stack.last() {
                    Some(&(top_indent, false)) if top_indent == line.indent => {}
                    _ => {
                        findings.push(PromptLintFinding {
                            code: PromptLintCode::AmbiguousBranchAlignment,
                            severity: PromptLintSeverity::Error,
                            line_number: line.line_number,
                            header_line_number: None,
                            header_indent: line.indent,
                            observed_indent: line.indent,
                            message: format!(
                                "`Else if` at indent {} has no unambiguous open `If` block at the same indentation",
                                line.indent
                            ),
                            line_excerpt: truncate_excerpt(line.raw),
                        });
                    }
                }
            }
            Some(BlockHeaderKind::Else) => {
                while let Some(&(top_indent, _)) = if_stack.last() {
                    if top_indent > line.indent {
                        if_stack.pop();
                    } else {
                        break;
                    }
                }
                match if_stack.last_mut() {
                    Some((top_indent, else_seen)) if *top_indent == line.indent && !*else_seen => {
                        *else_seen = true;
                        // If a deeper/same-indent flat parent `Else:` is already below us on the stack,
                        // keep track of the duplicate ambiguity too.
                    }
                    Some((top_indent, else_seen)) if *top_indent == line.indent && *else_seen => {
                        findings.push(PromptLintFinding {
                            code: PromptLintCode::AmbiguousBranchAlignment,
                            severity: PromptLintSeverity::Error,
                            line_number: line.line_number,
                            header_line_number: None,
                            header_indent: line.indent,
                            observed_indent: line.indent,
                            message: format!(
                                "duplicate `Else:` at indent {} without nested indentation makes inner vs outer `If` ownership ambiguous",
                                line.indent
                            ),
                            line_excerpt: truncate_excerpt(line.raw),
                        });
                    }
                    _ => {
                        findings.push(PromptLintFinding {
                            code: PromptLintCode::AmbiguousBranchAlignment,
                            severity: PromptLintSeverity::Error,
                            line_number: line.line_number,
                            header_line_number: None,
                            header_indent: line.indent,
                            observed_indent: line.indent,
                            message: format!(
                                "orphan `Else:` at indent {} has no matching open `If` block",
                                line.indent
                            ),
                            line_excerpt: truncate_excerpt(line.raw),
                        });
                    }
                }
            }
            Some(BlockHeaderKind::Loop) => {
                in_loop = true;
            }
            None => {
                // Plain statement bullet: pop any closed `If/Else` chain strictly deeper than or
                // at `indent` (Wait: if the previous line was a flat header at `indent`, this
                // statement is its flat body, so don't pop `== indent` when `prev_multiline_header`
                // was flat!).
                while let Some(&(top_indent, _)) = if_stack.last() {
                    if top_indent > line.indent {
                        if_stack.pop();
                    } else {
                        break;
                    }
                }
                if in_loop {
                    if let Some((_, else_indent)) = last_flat_else_line {
                        if line.indent <= else_indent {
                            flat_clauses_after_else.push((
                                line.line_number,
                                line.indent,
                                truncate_excerpt(line.raw),
                            ));
                        }
                    }
                }
            }
        }

        // Check indentation of the body immediately following a multi-line block header.
        if let Some(kind) = header_kind {
            block_headers_checked += 1;
            let explicit_delim = has_explicit_delimiter_for_block(&lines, idx);
            if !explicit_delim {
                if let Some(next_idx) = next_nonempty_index(&lines, idx) {
                    let next_line = &lines[next_idx];
                    if next_line.is_bullet {
                        let next_kind = classify_multiline_block_header(next_line.content);
                        if next_line.indent <= line.indent {
                            let is_nested_ctrl = matches!(
                                next_kind,
                                Some(BlockHeaderKind::If | BlockHeaderKind::Loop)
                            );
                            if is_nested_ctrl {
                                if in_loop {
                                    flat_nested_seen_in_loop = true;
                                }
                                findings.push(PromptLintFinding {
                                    code: PromptLintCode::FlatNestedControlFlow,
                                    severity: PromptLintSeverity::Error,
                                    line_number: next_line.line_number,
                                    header_line_number: Some(line.line_number),
                                    header_indent: line.indent,
                                    observed_indent: next_line.indent,
                                    message: format!(
                                        "nested control-flow header on line {} is at indent {} (same/less than parent block header on line {} at indent {}); require >= {} spaces of nested indentation or explicit scope delimiters",
                                        next_line.line_number,
                                        next_line.indent,
                                        line.line_number,
                                        line.indent,
                                        line.indent + MIN_INDENT_STEP
                                    ),
                                    line_excerpt: truncate_excerpt(next_line.raw),
                                });
                            } else {
                                if kind == BlockHeaderKind::Else && in_loop {
                                    last_flat_else_line = Some((line.line_number, line.indent));
                                    flat_clauses_after_else.clear();
                                }
                                findings.push(PromptLintFinding {
                                    code: PromptLintCode::UnindentedBlockBody,
                                    severity: PromptLintSeverity::Error,
                                    line_number: next_line.line_number,
                                    header_line_number: Some(line.line_number),
                                    header_indent: line.indent,
                                    observed_indent: next_line.indent,
                                    message: format!(
                                        "block header on line {} (indent {}) is followed by unindented bullet on line {} (indent {}); require >= {} spaces of indentation or explicit scope delimiters",
                                        line.line_number,
                                        line.indent,
                                        next_line.line_number,
                                        next_line.indent,
                                        line.indent + MIN_INDENT_STEP
                                    ),
                                    line_excerpt: truncate_excerpt(next_line.raw),
                                });
                            }
                        } else if next_line.indent < line.indent + MIN_INDENT_STEP {
                            findings.push(PromptLintFinding {
                                code: PromptLintCode::InsufficientIndentStep,
                                severity: PromptLintSeverity::Error,
                                line_number: next_line.line_number,
                                header_line_number: Some(line.line_number),
                                header_indent: line.indent,
                                observed_indent: next_line.indent,
                                message: format!(
                                    "block body on line {} uses only {} space(s) beyond header on line {} (indent {}); require >= {} spaces",
                                    next_line.line_number,
                                    next_line.indent - line.indent,
                                    line.line_number,
                                    line.indent,
                                    MIN_INDENT_STEP
                                ),
                                line_excerpt: truncate_excerpt(next_line.raw),
                            });
                        }
                    }
                }
            }
            prev_multiline_header = Some((line.line_number, line.indent, kind));
        } else {
            prev_multiline_header = None;
        }
    }

    flush_ambiguous_trailing(
        in_loop,
        flat_nested_seen_in_loop,
        last_flat_else_line,
        &flat_clauses_after_else,
        &mut findings,
    );

    PromptLintResult {
        task_id: task_id.to_string(),
        clean: findings.is_empty(),
        block_headers_checked,
        max_nesting_indent,
        findings,
    }
}

/// Lint an in-memory collection of `(task_id, prompt)` pairs.
pub fn lint_named_prompts(lockbox_id: &str, tasks: &[(&str, &str)]) -> LockboxPromptLintReport {
    let mut results = Vec::with_capacity(tasks.len());
    let mut clean_tasks = 0usize;
    let mut flagged_tasks = 0usize;
    let mut total_findings = 0usize;
    let mut findings_by_code: BTreeMap<String, usize> = BTreeMap::new();

    for &(task_id, prompt) in tasks {
        let res = lint_prompt_spec(task_id, prompt);
        if res.clean {
            clean_tasks += 1;
        } else {
            flagged_tasks += 1;
            total_findings += res.findings.len();
            for f in &res.findings {
                *findings_by_code
                    .entry(f.code.as_str().to_string())
                    .or_insert(0) += 1;
            }
        }
        results.push(res);
    }

    LockboxPromptLintReport {
        schema_version: PROMPT_LINT_REPORT_SCHEMA.to_string(),
        lockbox_id: lockbox_id.to_string(),
        total_tasks: tasks.len(),
        clean_tasks,
        flagged_tasks,
        total_findings,
        findings_by_code,
        passed: flagged_tasks == 0,
        tasks: results,
    }
}

/// Parse a serialized `public_tasks.json` lockbox pack and lint every task prompt.
pub fn lint_lockbox_pack(
    public_tasks_bytes: &[u8],
    limits: ParseLimits,
) -> Result<LockboxPromptLintReport, String> {
    let root = parse_bounded_bytes(public_tasks_bytes, limits)
        .map_err(|e| format!("parse public_tasks.json: {e}"))?;
    let obj = root
        .as_object()
        .ok_or_else(|| "public_tasks.json root must be a JSON object".to_string())?;
    let lockbox_id = obj
        .get("lockbox_id")
        .or_else(|| obj.get("population_id"))
        .and_then(JsonValue::as_str)
        .unwrap_or("unknown-lockbox")
        .to_string();
    let tasks_arr = obj
        .get("tasks")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| "public_tasks.json missing `tasks` array".to_string())?;

    let mut owned: Vec<(String, String)> = Vec::with_capacity(tasks_arr.len());
    for (idx, item) in tasks_arr.iter().enumerate() {
        let task_obj = item
            .as_object()
            .ok_or_else(|| format!("tasks[{idx}] must be a JSON object"))?;
        let task_id = task_obj
            .get("task_id")
            .or_else(|| task_obj.get("id"))
            .and_then(JsonValue::as_str)
            .ok_or_else(|| format!("tasks[{idx}] missing string `task_id`"))?;
        let prompt = task_obj
            .get("prompt")
            .and_then(JsonValue::as_str)
            .ok_or_else(|| {
                format!("tasks[{idx}] (`{task_id}`) has no string `prompt` field to lint")
            })?;
        owned.push((task_id.to_string(), prompt.to_string()));
    }

    let borrowed: Vec<(&str, &str)> = owned
        .iter()
        .map(|(id, p)| (id.as_str(), p.as_str()))
        .collect();
    Ok(lint_named_prompts(&lockbox_id, &borrowed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_nested_2_and_4_space_prompt_passes() {
        let prompt = "\
Compute the final integer dispatch score.
Given integer inputs: b0, w0, steps.
Rule:
Start with b = b0, w = w0.
Repeat for i = 0, 1, ..., steps - 1:
- If b >= 10:
  - b = b - 1
- Else:
  - If w >= 5:
    - b = b + 2
  - Else:
    - b = b + 1
- w = max(0, w - 1)
After all steps finish:
- If b >= 10: return b * 2.
- Else: return b + w.";
        let res = lint_prompt_spec("clean_nested", prompt);
        assert!(res.clean, "expected clean prompt, got {:?}", res.findings);
        assert_eq!(res.block_headers_checked, 4);
        assert_eq!(res.max_nesting_indent, 4);
    }

    #[test]
    fn stripped_flat_nested_bullets_are_flagged_like_wave_x7() {
        let prompt = "\
Rule:
Repeat for i = 0, 1, ..., steps - 1:
- gain = intake + (i % 4) * 14
- If h >= peak_heat and gain >= d:
- extra = gain - d
- h = min(max_heat, h + extra / 4)
- Else:
- If gain >= d:
- h = min(max_heat, h + gain - d)
- Else:
- pull = min(h, d - gain)
- h = h - pull
- d = max(18, d + (h % 13) - 6)
After all steps finish:
- If h >= low_heat: return h * 2.
- Else: return h.";
        let res = lint_prompt_spec("flat_thermal_dispatch", prompt);
        assert!(!res.clean);
        assert!(res.has_code(PromptLintCode::UnindentedBlockBody));
        assert!(res.has_code(PromptLintCode::FlatNestedControlFlow));
        assert!(res.has_code(PromptLintCode::AmbiguousTrailingClause));
    }

    #[test]
    fn one_space_indent_triggers_insufficient_indent_step() {
        let prompt = "\
Repeat for i = 0, 1, ..., steps - 1:
- If x > 0:
 - x = x - 1
- Else:
 - x = x + 1";
        let res = lint_prompt_spec("one_space", prompt);
        assert!(!res.clean);
        assert!(res.has_code(PromptLintCode::InsufficientIndentStep));
    }

    #[test]
    fn explicit_scope_delimiters_suppress_unindented_ambiguity() {
        let prompt = "\
Repeat for i = 0, 1, ..., steps - 1:
- If x > 0:
- x = x - 1
- Else:
- x = x + 1
- End if";
        let res = lint_prompt_spec("explicit_delims", prompt);
        assert!(
            res.clean,
            "explicit End if should pass, got {:?}",
            res.findings
        );
    }

    #[test]
    fn tab_indentation_is_flagged() {
        let prompt = "Repeat for i = 0, 1, ..., steps - 1:\n- If x > 0:\n\t- x = x - 1";
        let res = lint_prompt_spec("tabs", prompt);
        assert!(!res.clean);
        assert!(res.has_code(PromptLintCode::TabIndentation));
    }
}

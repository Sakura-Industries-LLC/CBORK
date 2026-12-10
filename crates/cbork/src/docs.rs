// Copyright (c) 2026 Sakura Industries LLC.
//
// SPDX-License-Identifier: AGPL-3.0-only

//! Markdown documentation rendering for CDDL sources.
//!
//! [`render_markdown`] turns one CDDL source into a Markdown document:
//! standalone `;!` documentation comments become Markdown prose and every
//! other run of CDDL content becomes a fenced code block with the `cddl`
//! info string.
//!
//! Line classification is shared with `cbork lint --doc` through
//! [`cbork_cddl_compiler::transform_to_markdown`], so the two never
//! disagree on what is documentation.

use std::path::{Path, PathBuf};

use cbork_cddl_compiler::{SyntheticLineKind, transform_to_markdown};
use console::Emoji;

/// Info string written after the opening fence of every CDDL block.
const FENCE_INFO: &str = "cddl";

/// Minimum number of backticks in a fence.
const MIN_FENCE_LEN: usize = 3;

/// Render a CDDL source as a whole-file Markdown document.
///
/// Rules:
///
/// * Each standalone `;!` line becomes one Markdown line, with the marker and one
///   optional separator space stripped (exactly as `cbork lint --doc` strips it).
/// * Each contiguous run of non-doc lines becomes one fenced block with the info string
///   `cddl`, holding those source lines verbatim after the run's leading and trailing
///   blank lines are removed. A run of blank lines only produces no fence.
/// * Exactly one blank line separates a fence from adjacent content.
/// * The fence is three backticks, or one more than the longest backtick run in the block
///   when that run has three or more backticks.
/// * The output uses `\n` line endings and ends with exactly one newline. A source with
///   no content at all renders as the empty string.
///
/// The function does no I/O and does not compile the schema.
#[must_use]
pub fn render_markdown(source: &str) -> String {
    let source_lines: Vec<&str> = source
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect();
    let synthetic = transform_to_markdown(source);

    let mut out: Vec<String> = Vec::new();
    let mut blank_pending = false;

    for line in synthetic.iter() {
        match &line.kind {
            SyntheticLineKind::DocLine { .. } => {
                let text = line.text.strip_suffix('\r').unwrap_or(&line.text);
                if text.trim().is_empty() {
                    // Outside fences a blank line is never repeated.
                    push_separator(&mut out);
                } else {
                    if blank_pending {
                        push_separator(&mut out);
                    }
                    out.push(text.to_owned());
                }
                blank_pending = false;
            },
            SyntheticLineKind::SpliceMarker {
                span_start,
                span_end,
            } => {
                let run = source_lines
                    .get(span_start.saturating_sub(1)..*span_end)
                    .unwrap_or_default();
                let content = trim_blank_edges(run);
                if content.is_empty() {
                    blank_pending = true;
                    continue;
                }
                push_separator(&mut out);
                push_fence(&mut out, content);
                blank_pending = true;
            },
            SyntheticLineKind::GeneratedBlank => {},
        }
    }

    let content = trim_blank_edges(&out);
    if content.is_empty() {
        return String::new();
    }
    let mut text = content.join("\n");
    text.push('\n');
    text
}

/// Execute the `cbork docs` subcommand.
///
/// Renders the `.cddl` file at `path` with [`render_markdown`] and writes it to
/// `<output>/<stem>.md`, creating `output` when it is missing and overwriting an
/// existing file of that name. Prints one line naming the written file.
///
/// Directory input and `detailed` (per-rule files) are not supported yet and are
/// reported as errors. Returns `false` after printing a message on any error.
#[must_use]
pub fn exec(
    path: &Path,
    output: &Path,
    detailed: bool,
) -> bool {
    if detailed {
        print_error(path, "--detailed is not supported yet");
        return false;
    }
    if path.is_dir() {
        print_error(path, "directory input is not supported yet");
        return false;
    }
    let source = match std::fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => {
            print_error(path, &format!("cannot read input: {error}"));
            return false;
        },
    };
    let Some(target) = output_file(path, output) else {
        print_error(path, "input has no file name");
        return false;
    };
    let rendered = render_markdown(&source);
    if let Err(error) = std::fs::create_dir_all(output) {
        print_error(output, &format!("cannot create output directory: {error}"));
        return false;
    }
    if let Err(error) = std::fs::write(&target, rendered) {
        print_error(&target, &format!("cannot write output: {error}"));
        return false;
    }
    println!("{} {}", Emoji::new("📝", "Wrote"), target.display());
    true
}

/// The Markdown file written for `path`: `<output>/<stem>.md`.
fn output_file(
    path: &Path,
    output: &Path,
) -> Option<PathBuf> {
    let stem = path.file_stem()?;
    let mut name = stem.to_os_string();
    name.push(".md");
    Some(output.join(name))
}

/// Print a `cbork docs` error for `path`.
fn print_error(
    path: &Path,
    message: &str,
) {
    println!(
        "{} {}: {message}",
        Emoji::new("🚨", "Docs Error"),
        path.display()
    );
}

/// Push one blank line unless the output is empty or already ends with a blank line.
fn push_separator(out: &mut Vec<String>) {
    if out.last().is_some_and(|last| !last.trim().is_empty()) {
        out.push(String::new());
    }
}

/// Push a fenced `cddl` block holding `content`.
fn push_fence<S: AsRef<str>>(
    out: &mut Vec<String>,
    content: &[S],
) {
    let longest = content
        .iter()
        .map(|line| longest_backtick_run(line.as_ref()))
        .max()
        .unwrap_or(0);
    let len = if longest >= MIN_FENCE_LEN {
        longest.saturating_add(1)
    } else {
        MIN_FENCE_LEN
    };
    let fence = "`".repeat(len);
    out.push(format!("{fence}{FENCE_INFO}"));
    out.extend(content.iter().map(|line| line.as_ref().to_owned()));
    out.push(fence);
}

/// Length of the longest run of consecutive backticks in `line`.
fn longest_backtick_run(line: &str) -> usize {
    let mut longest = 0usize;
    let mut current = 0usize;
    for ch in line.chars() {
        if ch == '`' {
            current = current.saturating_add(1);
            longest = longest.max(current);
        } else {
            current = 0;
        }
    }
    longest
}

/// Slice of `lines` without leading and trailing blank (whitespace-only) lines.
fn trim_blank_edges<S: AsRef<str>>(lines: &[S]) -> &[S] {
    let is_blank = |line: &S| line.as_ref().trim().is_empty();
    let start = lines
        .iter()
        .position(|l| !is_blank(l))
        .unwrap_or(lines.len());
    let end = lines
        .iter()
        .rposition(|l| !is_blank(l))
        .map_or(start, |idx| idx.saturating_add(1));
    lines.get(start..end).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::render_markdown;

    #[test]
    fn empty_input_renders_empty() {
        assert_eq!(render_markdown(""), "");
        assert_eq!(render_markdown("\n\n  \n"), "");
    }

    #[test]
    fn missing_trailing_newline_is_added() {
        assert_eq!(
            render_markdown(";! # Title\na = int"),
            "# Title\n\n```cddl\na = int\n```\n"
        );
    }

    #[test]
    fn crlf_input_renders_lf() {
        assert_eq!(
            render_markdown(";! # Title\r\na = int\r\n"),
            "# Title\n\n```cddl\na = int\n```\n"
        );
    }

    #[test]
    fn blank_only_run_between_doc_blocks_is_one_blank_line() {
        assert_eq!(
            render_markdown(";! First.\n\n\n\n;! Second.\n"),
            "First.\n\nSecond.\n"
        );
    }

    #[test]
    fn run_edges_are_trimmed_and_separated_by_one_blank() {
        assert_eq!(
            render_markdown(";! Doc.\n\n\na = int\n\nb = tstr\n\n\n;! More.\n"),
            "Doc.\n\n```cddl\na = int\n\nb = tstr\n```\n\nMore.\n"
        );
    }

    #[test]
    fn doc_blank_line_after_fence_is_not_doubled() {
        assert_eq!(
            render_markdown("a = int\n;!\n;! Text.\n"),
            "```cddl\na = int\n```\n\nText.\n"
        );
    }

    #[test]
    fn repeated_blank_doc_lines_collapse_to_one() {
        assert_eq!(render_markdown(";! a\n;!\n;!\n;! b\n"), "a\n\nb\n");
    }

    #[test]
    fn blank_doc_blank_run_blank_doc_collapse_to_one() {
        assert_eq!(render_markdown(";! a\n;!\n\n;!\n;! b\n"), "a\n\nb\n");
    }

    #[test]
    fn fence_lengthens_for_three_backticks() {
        assert_eq!(
            render_markdown("a = \"```\"\n"),
            "````cddl\na = \"```\"\n````\n"
        );
        assert_eq!(
            render_markdown("a = \"`````\"\n"),
            "``````cddl\na = \"`````\"\n``````\n"
        );
    }

    #[test]
    fn two_backticks_keep_default_fence() {
        assert_eq!(
            render_markdown("a = \"``\"\n"),
            "```cddl\na = \"``\"\n```\n"
        );
    }

    #[test]
    fn undocumented_file_is_one_fence() {
        assert_eq!(
            render_markdown("; comment\na = int\n\nb = tstr\n"),
            "```cddl\n; comment\na = int\n\nb = tstr\n```\n"
        );
    }

    #[test]
    fn doc_line_inside_rule_body_splits_fence() {
        assert_eq!(
            render_markdown("a = {\n  x: int,\n  ;! Field y.\n  y: tstr,\n}\n"),
            "```cddl\na = {\n  x: int,\n```\n\nField y.\n\n```cddl\n  y: tstr,\n}\n```\n"
        );
    }
}

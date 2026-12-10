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

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use cbork_cddl_compiler::{
    CompiledCDDL, DocScan, MetaData, SyntheticLineKind, WrappedNode, rule_name, scan_doc_blocks,
    transform_to_markdown,
};
use console::Emoji;

use crate::lint::{RecursiveScanOptions, discover_cddl_files};

/// Info string written after the opening fence of every CDDL block.
const FENCE_INFO: &str = "cddl";

/// Minimum number of backticks in a fence.
const MIN_FENCE_LEN: usize = 3;

/// Deepest heading level that starts a new section in per-rule output.
const MAX_BOUNDARY_LEVEL: usize = 3;

/// Heading level that governs a rule's section.
const RULE_HEADING_LEVEL: usize = 3;

/// Where one rendered Markdown line came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineSource {
    /// A documentation line from the given 1-based source line.
    Doc(usize),
    /// A line of a generated `cddl` fence covering the inclusive 1-based source range.
    Fence {
        /// First source line of the run the fence holds.
        start: usize,
        /// Last source line of the run the fence holds.
        end: usize,
    },
    /// A separator blank line.
    Blank,
}

/// One line of the whole-file rendering together with its provenance.
#[derive(Debug, Clone)]
struct RenderedLine {
    /// Line text without the newline.
    text: String,
    /// Where the line came from.
    source: LineSource,
}

impl AsRef<str> for RenderedLine {
    fn as_ref(&self) -> &str {
        &self.text
    }
}

/// A top-level rule defined in a CDDL source file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleDefinition {
    /// Rule name without any generic parameter list.
    pub name: String,
    /// 1-based source line where the rule starts.
    pub line: usize,
}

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
    join_lines(&render_lines(source))
}

/// Render the per-rule sections of a CDDL source for `cbork docs --detailed`.
///
/// `rules` lists the top-level rules defined in `source`, in source order. The result
/// holds one `(rule name, Markdown)` pair per distinct rule name, in order of first
/// definition. Each Markdown text is an excerpt of [`render_markdown`] for `source`:
///
/// * Section boundaries are ATX headings of level 1 to 3 on documentation lines that are
///   not inside a Markdown fenced block of the documentation. Generated `cddl` fences are
///   never searched for headings.
/// * When the nearest boundary before the fence holding the rule is a level-3 heading,
///   the section runs from that heading up to the next boundary or the end of the file.
/// * Otherwise the section starts at the documentation block bound to the rule (as
///   reported by [`scan_doc_blocks`]), or at the fence holding the rule when no block is
///   bound, and ends the same way.
/// * Leading and trailing blank lines are trimmed; the text ends with one newline.
/// * A name defined more than once gets its distinct sections in source order, separated
///   by one blank line.
///
/// Rules whose source line is not inside any generated fence produce no entry.
/// The function does no I/O and does not compile the schema.
#[must_use]
pub fn render_rule_sections(
    source: &str,
    rules: &[RuleDefinition],
) -> Vec<(String, String)> {
    let lines = render_lines(source);
    let boundaries = section_boundaries(&lines);
    let scan = scan_doc_blocks(source);

    let mut grouped: Vec<(String, Vec<String>)> = Vec::new();
    for rule in rules {
        let Some(section) = rule_section(&lines, &boundaries, &scan, rule.line) else {
            continue;
        };
        if let Some((_, sections)) = grouped.iter_mut().find(|(name, _)| *name == rule.name) {
            if !sections.contains(&section) {
                sections.push(section);
            }
        } else {
            grouped.push((rule.name.clone(), vec![section]));
        }
    }
    grouped
        .into_iter()
        .map(|(name, sections)| (name, sections.join("\n")))
        .collect()
}

/// Execute the `cbork docs` subcommand.
///
/// For a file `path`, renders it with [`render_markdown`] and writes
/// `<output>/<stem>.md`. For a directory `path`, renders every `.cddl` file found
/// by the recursive lint discovery (ignore files honoured, hidden entries and `.git`
/// skipped) and writes `<output>/<relative path with extension md>`, mirroring the
/// source tree. Missing directories are created and existing files overwritten.
/// Prints one line per written file.
///
/// With `detailed`, each input file is also compiled and one
/// `<stem>-<rule name>.md` per distinct top-level rule name defined in that file is
/// written beside `<stem>.md` (see [`render_rule_sections`]). A file that does not
/// compile still gets `<stem>.md`; its per-rule files are skipped and the error is
/// reported.
///
/// The complete set of output paths is planned before anything is written. When two
/// outputs map to the same path, both sources are reported and nothing is written.
/// A failure for one file is reported and the remaining files are still processed.
/// Returns `false` after printing a message on any error.
#[must_use]
pub fn exec(
    path: &Path,
    output: &Path,
    detailed: bool,
) -> bool {
    let Some(plan) = plan_outputs(path, output) else {
        return false;
    };
    let mut ok = true;
    let mut writes = Vec::new();
    for item in &plan {
        ok &= render_one(item, detailed, &mut writes);
    }
    if !check_collisions(&writes) {
        return false;
    }
    for write in &writes {
        ok &= write_one(write);
    }
    ok
}

/// One planned rendering: a `.cddl` source and the Markdown file written for it.
struct PlannedOutput {
    /// The `.cddl` source file.
    source: PathBuf,
    /// The Markdown file to write.
    target: PathBuf,
}

/// One rendered file that is ready to be written.
struct PlannedWrite {
    /// The `.cddl` source file the content comes from.
    source: PathBuf,
    /// The Markdown file to write.
    target: PathBuf,
    /// The Markdown content.
    content: String,
}

/// Plan every output for `path`, in deterministic discovery order.
///
/// Prints a message and returns `None` when nothing can be planned.
fn plan_outputs(
    path: &Path,
    output: &Path,
) -> Option<Vec<PlannedOutput>> {
    if !path.is_dir() {
        let Some(target) = output_file(path, output) else {
            print_error(path, "input has no file name");
            return None;
        };
        return Some(vec![PlannedOutput {
            source: path.to_path_buf(),
            target,
        }]);
    }
    let scan = RecursiveScanOptions {
        respect_ignore_files: true,
        include_hidden: false,
    };
    let files = match discover_cddl_files(path, scan) {
        Ok(files) => files,
        Err(error) => {
            print_error(path, &format!("cannot scan directory: {error}"));
            return None;
        },
    };
    if files.is_empty() {
        print_error(path, "no .cddl files found");
        return None;
    }
    let mut plan = Vec::with_capacity(files.len());
    for source in files {
        let Ok(relative) = source.strip_prefix(path) else {
            print_error(&source, "file is outside the input directory");
            return None;
        };
        let target = output.join(relative.with_extension("md"));
        plan.push(PlannedOutput { source, target });
    }
    Some(plan)
}

/// Read and render one planned output, appending its files to `writes`.
///
/// Prints an error and returns `false` when the source cannot be read, or, in
/// `detailed` mode, cannot be compiled; the whole-file output is still planned in the
/// latter case.
fn render_one(
    item: &PlannedOutput,
    detailed: bool,
    writes: &mut Vec<PlannedWrite>,
) -> bool {
    let source = match std::fs::read_to_string(&item.source) {
        Ok(source) => source,
        Err(error) => {
            print_error(&item.source, &format!("cannot read input: {error}"));
            return false;
        },
    };
    writes.push(PlannedWrite {
        source: item.source.clone(),
        target: item.target.clone(),
        content: render_markdown(&source),
    });
    if !detailed {
        return true;
    }
    let rules = match discover_rules(&item.source) {
        Ok(rules) => rules,
        Err(error) => {
            print_error(
                &item.source,
                &format!("cannot compile, per-rule files skipped:\n{error}"),
            );
            return false;
        },
    };
    let Some(stem) = item.target.file_stem() else {
        print_error(&item.target, "output has no file name");
        return false;
    };
    for (name, content) in render_rule_sections(&source, &rules) {
        let mut file_name = stem.to_os_string();
        file_name.push(format!("-{name}.md"));
        writes.push(PlannedWrite {
            source: item.source.clone(),
            target: item.target.with_file_name(file_name),
            content,
        });
    }
    true
}

/// Compile `path` and list the top-level rules defined in that file, in source order.
///
/// `user_nodes` also holds definitions spliced in from included or imported files, so
/// rule lines are kept only when their origin is `path` itself. Compiler-generated rules
/// (marked [`MetaData::Generated`]) are skipped.
fn discover_rules(path: &Path) -> Result<Vec<RuleDefinition>, cbork_cddl_compiler::CompileError> {
    let compiled = CompiledCDDL::compile(path, None)?;
    let mut rules = Vec::new();
    for node in &compiled.user_nodes {
        let WrappedNode::RuleLine {
            origin, metadata, ..
        } = node
        else {
            continue;
        };
        if metadata.contains(&MetaData::Generated) || origin.source_path != compiled.source_path {
            continue;
        }
        if let Some(name) = rule_name(node) {
            rules.push(RuleDefinition {
                name,
                line: origin.line,
            });
        }
    }
    rules.sort_by_key(|rule| rule.line);
    Ok(rules)
}

/// Report every planned output path that more than one output maps to.
///
/// Returns `true` when all paths are distinct.
fn check_collisions(writes: &[PlannedWrite]) -> bool {
    let mut seen: HashMap<&Path, &Path> = HashMap::new();
    let mut ok = true;
    for write in writes {
        if let Some(first) = seen.get(write.target.as_path()) {
            print_error(
                &write.target,
                &format!(
                    "output path collision between {} and {}; nothing written",
                    first.display(),
                    write.source.display()
                ),
            );
            ok = false;
        } else {
            seen.insert(&write.target, &write.source);
        }
    }
    ok
}

/// Write one rendered file; prints the result line or an error.
fn write_one(write: &PlannedWrite) -> bool {
    if let Some(parent) = write.target.parent()
        && let Err(error) = std::fs::create_dir_all(parent)
    {
        print_error(parent, &format!("cannot create output directory: {error}"));
        return false;
    }
    if let Err(error) = std::fs::write(&write.target, &write.content) {
        print_error(&write.target, &format!("cannot write output: {error}"));
        return false;
    }
    println!("{} {}", Emoji::new("📝", "Wrote"), write.target.display());
    true
}

/// The Markdown file written for a single input file: `<output>/<stem>.md`.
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

/// Render `source` into Markdown lines with provenance.
///
/// The result has no leading or trailing blank line and never two blank lines in a row
/// outside a fence.
fn render_lines(source: &str) -> Vec<RenderedLine> {
    let source_lines: Vec<&str> = source
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect();
    let synthetic = transform_to_markdown(source);

    let mut out: Vec<RenderedLine> = Vec::new();
    let mut blank_pending = false;

    for line in synthetic.iter() {
        match &line.kind {
            SyntheticLineKind::DocLine { source_line, .. } => {
                let text = line.text.strip_suffix('\r').unwrap_or(&line.text);
                if text.trim().is_empty() {
                    // Outside fences a blank line is never repeated.
                    push_separator(&mut out);
                } else {
                    if blank_pending {
                        push_separator(&mut out);
                    }
                    out.push(RenderedLine {
                        text: text.to_owned(),
                        source: LineSource::Doc(*source_line),
                    });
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
                push_fence(&mut out, content, LineSource::Fence {
                    start: *span_start,
                    end: *span_end,
                });
                blank_pending = true;
            },
            SyntheticLineKind::GeneratedBlank => {},
        }
    }

    while out.last().is_some_and(|last| last.text.trim().is_empty()) {
        out.pop();
    }
    out
}

/// Join rendered lines into a document that ends with exactly one newline.
///
/// Leading and trailing blank lines are dropped; no lines give the empty string.
fn join_lines(lines: &[RenderedLine]) -> String {
    let content = trim_blank_edges(lines);
    if content.is_empty() {
        return String::new();
    }
    let mut text = content
        .iter()
        .map(|line| line.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    text.push('\n');
    text
}

/// Indices of the rendered lines that are section boundaries.
///
/// A boundary is an ATX heading of level 1 to 3 on a documentation line that is not
/// inside a Markdown fenced block of the documentation. Fence lines are skipped and do
/// not affect the documentation fence state. Returns `(index, level)` pairs in order.
fn section_boundaries(lines: &[RenderedLine]) -> Vec<(usize, usize)> {
    let mut open_fence: Option<(char, usize)> = None;
    let mut boundaries = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        if !matches!(line.source, LineSource::Doc(_)) {
            continue;
        }
        let text = line.text.as_str();
        if let Some((marker, len)) = open_fence {
            if is_fence_close(text, marker, len) {
                open_fence = None;
            }
            continue;
        }
        if let Some(fence) = fence_open(text) {
            open_fence = Some(fence);
            continue;
        }
        if let Some(level) = atx_heading_level(text)
            && level <= MAX_BOUNDARY_LEVEL
        {
            boundaries.push((idx, level));
        }
    }
    boundaries
}

/// The Markdown section for the rule starting at source line `rule_line`.
fn rule_section(
    lines: &[RenderedLine],
    boundaries: &[(usize, usize)],
    scan: &DocScan,
    rule_line: usize,
) -> Option<String> {
    let fence_idx = lines.iter().position(|line| {
        matches!(line.source, LineSource::Fence { start, end } if start <= rule_line && rule_line <= end)
    })?;
    let previous = boundaries.iter().rev().find(|(idx, _)| *idx < fence_idx);
    let end = boundaries
        .iter()
        .find(|(idx, _)| *idx > fence_idx)
        .map_or(lines.len(), |(idx, _)| *idx);
    let start = if let Some(&(idx, RULE_HEADING_LEVEL)) = previous {
        idx
    } else {
        let floor = previous.map_or(0, |(idx, _)| idx.saturating_add(1));
        bound_doc_start(lines, scan, rule_line)
            .filter(|idx| *idx >= floor && *idx < fence_idx)
            .unwrap_or(fence_idx)
    };
    let text = join_lines(lines.get(start..end)?);
    (!text.is_empty()).then_some(text)
}

/// Index of the first rendered line of the documentation block bound to `rule_line`.
fn bound_doc_start(
    lines: &[RenderedLine],
    scan: &DocScan,
    rule_line: usize,
) -> Option<usize> {
    let (block, _) = scan
        .iter()
        .find(|(_, binding)| binding.definition_line == Some(rule_line))?;
    lines.iter().position(|line| {
        matches!(line.source, LineSource::Doc(n) if block.start_line <= n && n <= block.end_line)
    })
}

/// Level of an ATX heading line (1 to 6), or `None` when `line` is not one.
fn atx_heading_level(line: &str) -> Option<usize> {
    let rest = strip_markdown_indent(line)?;
    let after = rest.trim_start_matches('#');
    let level = rest.len().saturating_sub(after.len());
    if !(1..=6).contains(&level) {
        return None;
    }
    (after.is_empty() || after.starts_with([' ', '\t'])).then_some(level)
}

/// Opening marker character and length of a Markdown fenced block, or `None`.
fn fence_open(line: &str) -> Option<(char, usize)> {
    let rest = strip_markdown_indent(line)?;
    let marker = rest.chars().next().filter(|ch| matches!(ch, '`' | '~'))?;
    let after = rest.trim_start_matches(marker);
    let len = rest.len().saturating_sub(after.len());
    if len < MIN_FENCE_LEN || (marker == '`' && after.contains('`')) {
        return None;
    }
    Some((marker, len))
}

/// Whether `line` closes a Markdown fenced block opened with `len` × `marker`.
fn is_fence_close(
    line: &str,
    marker: char,
    len: usize,
) -> bool {
    let Some(rest) = strip_markdown_indent(line) else {
        return false;
    };
    let after = rest.trim_start_matches(marker);
    rest.len().saturating_sub(after.len()) >= len && after.trim().is_empty()
}

/// `line` without up to three leading spaces, or `None` when it is indented further.
fn strip_markdown_indent(line: &str) -> Option<&str> {
    let rest = line.trim_start_matches(' ');
    (line.len().saturating_sub(rest.len()) <= 3).then_some(rest)
}

/// Push one blank line unless the output is empty or already ends with a blank line.
fn push_separator(out: &mut Vec<RenderedLine>) {
    if out.last().is_some_and(|last| !last.text.trim().is_empty()) {
        out.push(RenderedLine {
            text: String::new(),
            source: LineSource::Blank,
        });
    }
}

/// Push a fenced `cddl` block holding `content`, every line tagged with `source`.
fn push_fence(
    out: &mut Vec<RenderedLine>,
    content: &[&str],
    source: LineSource,
) {
    let longest = content
        .iter()
        .map(|line| longest_backtick_run(line))
        .max()
        .unwrap_or(0);
    let len = if longest >= MIN_FENCE_LEN {
        longest.saturating_add(1)
    } else {
        MIN_FENCE_LEN
    };
    let fence = "`".repeat(len);
    out.push(RenderedLine {
        text: format!("{fence}{FENCE_INFO}"),
        source,
    });
    out.extend(content.iter().map(|line| {
        RenderedLine {
            text: (*line).to_owned(),
            source,
        }
    }));
    out.push(RenderedLine {
        text: fence,
        source,
    });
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
    use super::{
        RuleDefinition, atx_heading_level, render_lines, render_markdown, render_rule_sections,
        section_boundaries,
    };

    fn rule(
        name: &str,
        line: usize,
    ) -> RuleDefinition {
        RuleDefinition {
            name: name.to_owned(),
            line,
        }
    }

    /// Text of every boundary line found in the rendering of `source`.
    fn boundary_texts(source: &str) -> Vec<(String, usize)> {
        let lines = render_lines(source);
        section_boundaries(&lines)
            .into_iter()
            .filter_map(|(idx, level)| lines.get(idx).map(|line| (line.text.clone(), level)))
            .collect()
    }

    #[test]
    fn atx_heading_levels() {
        assert_eq!(atx_heading_level("# A"), Some(1));
        assert_eq!(atx_heading_level("### A"), Some(3));
        assert_eq!(atx_heading_level("   ## A"), Some(2));
        assert_eq!(atx_heading_level("#"), Some(1));
        assert_eq!(atx_heading_level("####### A"), None);
        assert_eq!(atx_heading_level("#A"), None);
        assert_eq!(atx_heading_level("    # A"), None);
        assert_eq!(atx_heading_level("text # A"), None);
    }

    #[test]
    fn boundaries_are_levels_one_to_three_on_doc_lines() {
        let source = ";! # One\n;! ## Two\n;! ### Three\n;! #### Four\na = int\n";
        assert_eq!(boundary_texts(source), vec![
            ("# One".to_owned(), 1),
            ("## Two".to_owned(), 2),
            ("### Three".to_owned(), 3),
        ]);
    }

    #[test]
    fn headings_inside_doc_fences_are_not_boundaries() {
        let source = ";! ### A\n;!\n;! ```text\n;! # not\n;! ```\n;! ~~~~\n;! ## nor\n;! ~~~\n;! \
                      ## still\n;! ~~~~\n;! ## Real\n";
        assert_eq!(boundary_texts(source), vec![
            ("### A".to_owned(), 3),
            ("## Real".to_owned(), 2),
        ]);
    }

    #[test]
    fn cddl_fences_are_never_searched() {
        let source = "a = int ; # comment\n# = 1\n";
        let none: Vec<(String, usize)> = Vec::new();
        assert_eq!(boundary_texts(source), none);
    }

    #[test]
    fn sections_follow_heading_rules() {
        let source = "\
;! ## Group
;!
;! Intro.

;! Bound doc.
a = int

;! ### `b`
;!
;! #### Detail
b = int
c = int
;! ### `d`
d = int
";
        let sections = render_rule_sections(source, &[
            rule("a", 6),
            rule("b", 11),
            rule("c", 12),
            rule("d", 14),
        ]);
        assert_eq!(sections, vec![
            (
                "a".to_owned(),
                "Bound doc.\n\n```cddl\na = int\n```\n".to_owned()
            ),
            (
                "b".to_owned(),
                "### `b`\n\n#### Detail\n\n```cddl\nb = int\nc = int\n```\n".to_owned()
            ),
            (
                "c".to_owned(),
                "### `b`\n\n#### Detail\n\n```cddl\nb = int\nc = int\n```\n".to_owned()
            ),
            (
                "d".to_owned(),
                "### `d`\n\n```cddl\nd = int\n```\n".to_owned()
            ),
        ]);
    }

    #[test]
    fn undocumented_rule_without_heading_is_its_fence() {
        let source = "a = int\n\n;! Orphan text.\n\nb = int\n";
        let sections = render_rule_sections(source, &[rule("b", 5)]);
        assert_eq!(sections, vec![(
            "b".to_owned(),
            "```cddl\nb = int\n```\n".to_owned()
        )]);
    }

    #[test]
    fn repeated_rule_joins_distinct_sections() {
        let source = ";! ### One\na = 1\n;! ### Two\na /= 2\n";
        let sections = render_rule_sections(source, &[rule("a", 2), rule("a", 4)]);
        assert_eq!(sections, vec![(
            "a".to_owned(),
            "### One\n\n```cddl\na = 1\n```\n\n### Two\n\n```cddl\na /= 2\n```\n".to_owned()
        )]);
    }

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

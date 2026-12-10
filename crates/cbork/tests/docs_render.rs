// Copyright (c) 2026 Sakura Industries LLC.
//
// SPDX-License-Identifier: AGPL-3.0-only

//! Fixture tests for Markdown documentation rendering.
//!
//! Every `.cddl` file under `tests/fixtures/docs/input/` is rendered with
//! [`cbork::docs::render_markdown`] and compared byte-for-byte with the file
//! at the same relative path, extension `md`, under
//! `tests/fixtures/docs/expected/dir/`. Expected files without a matching
//! input fail the test too.
//!
//! [`cbork::docs::exec`] is run on a single input file and on the input
//! directory, each into a fresh temporary directory, and the written trees are
//! compared with `expected/file/` and `expected/dir/`.

#![allow(clippy::expect_used, reason = "Allowed in tests")]

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

/// A unique, empty-at-start temporary directory that is removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "cbork-docs-{label}-{}-{unique}",
            std::process::id()
        ));
        if path.exists() {
            std::fs::remove_dir_all(&path).expect("remove stale temporary directory");
        }
        std::fs::create_dir_all(&path).expect("create temporary directory");
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        // Best-effort cleanup: a failure to remove must not mask the test result.
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn fixtures_dir() -> PathBuf {
    PathBuf::from("tests/fixtures/docs")
}

/// All files below `root`, as sorted paths relative to `root`.
fn files_below(root: &Path) -> BTreeSet<PathBuf> {
    let mut found = BTreeSet::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).expect("readable fixture directory") {
            let path = entry.expect("fixture directory entry").path();
            if path.is_dir() {
                pending.push(path);
            } else {
                found.insert(
                    path.strip_prefix(root)
                        .expect("path below fixture root")
                        .to_path_buf(),
                );
            }
        }
    }
    found
}

#[test]
fn whole_file_rendering_matches_expected_tree() {
    let input_root = fixtures_dir().join("input");
    let expected_root = fixtures_dir().join("expected/dir");

    let inputs: BTreeSet<PathBuf> = files_below(&input_root)
        .into_iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "cddl"))
        .collect();
    assert!(!inputs.is_empty(), "no fixture inputs in {input_root:?}");

    let mut expected_names = BTreeSet::new();
    for input in &inputs {
        let source = std::fs::read_to_string(input_root.join(input)).expect("readable input");
        let expected_name = input.with_extension("md");
        let expected_path = expected_root.join(&expected_name);
        assert!(
            expected_path.is_file(),
            "missing expected file {expected_path:?}"
        );
        let expected = std::fs::read_to_string(&expected_path).expect("readable expected file");
        let rendered = cbork::docs::render_markdown(&source);
        assert_eq!(
            rendered, expected,
            "rendering of {input:?} differs from {expected_path:?}"
        );
        expected_names.insert(expected_name);
    }

    let actual_names = files_below(&expected_root);
    let orphans: Vec<&PathBuf> = actual_names.difference(&expected_names).collect();
    assert!(
        orphans.is_empty(),
        "expected files without an input: {orphans:?}"
    );
}

/// Assert that `actual` holds exactly the files of `expected`, byte-for-byte.
fn assert_same_tree(
    actual: &Path,
    expected: &Path,
) {
    let actual_names = files_below(actual);
    let expected_names = files_below(expected);
    assert_eq!(actual_names, expected_names, "written file set differs");
    for name in &expected_names {
        let written = std::fs::read(actual.join(name)).expect("readable written file");
        let wanted = std::fs::read(expected.join(name)).expect("readable expected file");
        assert_eq!(written, wanted, "{} differs from expected", name.display());
    }
}

#[test]
fn single_file_exec_matches_expected_tree() {
    let temp = TempDir::new("file");
    let output = temp.0.join("nested/out");
    let input = fixtures_dir().join("input/schema.cddl");
    assert!(cbork::docs::exec(&input, &output, false));
    assert_same_tree(&output, &fixtures_dir().join("expected/file"));
}

#[test]
fn single_file_exec_overwrites_and_leaves_other_files() {
    let temp = TempDir::new("overwrite");
    let output = temp.0.clone();
    std::fs::write(output.join("schema.md"), "stale\n").expect("write stale output");
    std::fs::write(output.join("other.txt"), "keep\n").expect("write unrelated file");
    let input = fixtures_dir().join("input/schema.cddl");
    assert!(cbork::docs::exec(&input, &output, false));
    let expected = std::fs::read(fixtures_dir().join("expected/file/schema.md"))
        .expect("readable expected file");
    assert_eq!(
        std::fs::read(output.join("schema.md")).expect("readable output"),
        expected
    );
    assert_eq!(
        std::fs::read_to_string(output.join("other.txt")).expect("readable unrelated file"),
        "keep\n"
    );
}

#[test]
fn missing_input_fails_and_writes_nothing() {
    let temp = TempDir::new("missing");
    let output = temp.0.join("out");
    let input = fixtures_dir().join("input/does-not-exist.cddl");
    assert!(!cbork::docs::exec(&input, &output, false));
    assert!(!output.exists(), "output directory must not be created");
}

#[test]
fn single_file_detailed_exec_matches_expected_tree() {
    let temp = TempDir::new("file-detailed");
    let output = temp.0.join("out");
    assert!(cbork::docs::exec(
        &fixtures_dir().join("input/schema.cddl"),
        &output,
        true
    ));
    assert_same_tree(&output, &fixtures_dir().join("expected/file-detailed"));
}

#[test]
fn directory_detailed_exec_matches_expected_tree() {
    let temp = TempDir::new("dir-detailed");
    let output = temp.0.join("out");
    assert!(cbork::docs::exec(
        &fixtures_dir().join("input"),
        &output,
        true
    ));
    assert_same_tree(&output, &fixtures_dir().join("expected/dir-detailed"));
}

#[test]
fn detailed_rule_files_are_excerpts_of_whole_file() {
    let expected_root = fixtures_dir().join("expected/dir-detailed");
    let whole_files = files_below(&fixtures_dir().join("expected/dir"));
    for name in files_below(&expected_root) {
        if whole_files.contains(&name) {
            continue;
        }
        let rule_text = std::fs::read_to_string(expected_root.join(&name)).expect("readable");
        let file_name = name.to_string_lossy().into_owned();
        let whole_name = whole_files
            .iter()
            .filter(|whole| {
                let stem = whole.with_extension("").to_string_lossy().into_owned();
                file_name.starts_with(&format!("{stem}-"))
            })
            .max_by_key(|whole| whole.as_os_str().len())
            .expect("per-rule file has a whole-file output");
        let whole = std::fs::read_to_string(expected_root.join(whole_name)).expect("readable");
        assert!(rule_text.ends_with('\n') && !rule_text.ends_with("\n\n"));
        for part in rule_text.split("\n\n### ") {
            let excerpt = part.trim_end_matches('\n');
            assert!(
                whole.contains(excerpt.trim_start_matches("### ")),
                "{file_name}: section is not an excerpt of {whole_name:?}"
            );
        }
    }
}

#[test]
fn detailed_collision_writes_nothing() {
    let temp = TempDir::new("collision");
    let input = temp.0.join("src");
    std::fs::create_dir_all(&input).expect("create input directory");
    std::fs::write(input.join("a.cddl"), "b = int\n").expect("write a.cddl");
    std::fs::write(input.join("a-b.cddl"), "x = int\n").expect("write a-b.cddl");
    let output = temp.0.join("out");
    assert!(!cbork::docs::exec(&input, &output, true));
    assert!(!output.exists(), "nothing may be written on a collision");
}

#[test]
fn detailed_compile_failure_keeps_whole_file_output() {
    let temp = TempDir::new("compile-failure");
    let input = temp.0.join("src");
    std::fs::create_dir_all(&input).expect("create input directory");
    std::fs::write(input.join("bad.cddl"), ";! # Bad\nbad = [\n").expect("write bad.cddl");
    std::fs::write(input.join("good.cddl"), "good = int\n").expect("write good.cddl");
    let output = temp.0.join("out");
    assert!(!cbork::docs::exec(&input, &output, true));
    assert_eq!(
        files_below(&output),
        BTreeSet::from([
            PathBuf::from("bad.md"),
            PathBuf::from("good-good.md"),
            PathBuf::from("good.md"),
        ])
    );
    assert_eq!(
        std::fs::read_to_string(output.join("bad.md")).expect("readable output"),
        "# Bad\n\n```cddl\nbad = [\n```\n"
    );
}

#[test]
fn directory_exec_matches_expected_tree() {
    let temp = TempDir::new("dir");
    let output = temp.0.join("nested/out");
    assert!(cbork::docs::exec(
        &fixtures_dir().join("input"),
        &output,
        false
    ));
    assert_same_tree(&output, &fixtures_dir().join("expected/dir"));
}

#[test]
fn directory_exec_is_deterministic() {
    let temp = TempDir::new("dir-repeat");
    let first = temp.0.join("first");
    let second = temp.0.join("second");
    let input = fixtures_dir().join("input");
    assert!(cbork::docs::exec(&input, &first, false));
    assert!(cbork::docs::exec(&input, &second, false));
    assert_same_tree(&second, &first);
}

#[test]
fn empty_directory_fails_and_writes_nothing() {
    let temp = TempDir::new("empty");
    let input = temp.0.join("src");
    std::fs::create_dir_all(input.join("sub")).expect("create input tree");
    std::fs::write(input.join("sub/readme.txt"), "not cddl\n").expect("write non-cddl file");
    let output = temp.0.join("out");
    assert!(!cbork::docs::exec(&input, &output, false));
    assert!(!output.exists(), "output directory must not be created");
}

#[test]
fn directory_exec_skips_hidden_and_ignored_entries() {
    let temp = TempDir::new("skip");
    let input = temp.0.join("src");
    std::fs::create_dir_all(input.join(".hidden")).expect("create hidden directory");
    std::fs::create_dir_all(input.join("skipped")).expect("create ignored directory");
    std::fs::write(input.join("kept.cddl"), "kept = int\n").expect("write kept file");
    std::fs::write(input.join(".hidden/secret.cddl"), "secret = int\n").expect("write hidden file");
    std::fs::write(input.join("skipped/gone.cddl"), "gone = int\n").expect("write ignored file");
    std::fs::write(input.join(".ignore"), "skipped/\n").expect("write ignore file");
    let output = temp.0.join("out");
    assert!(cbork::docs::exec(&input, &output, false));
    assert_eq!(
        files_below(&output),
        BTreeSet::from([PathBuf::from("kept.md")])
    );
    assert_eq!(
        std::fs::read_to_string(output.join("kept.md")).expect("readable output"),
        "```cddl\nkept = int\n```\n"
    );
}

#[test]
fn blocked_target_fails() {
    let temp = TempDir::new("blocked");
    let blocker = temp.0.join("file-not-dir");
    std::fs::write(&blocker, "x").expect("write blocking file");
    let input = fixtures_dir().join("input/schema.cddl");
    assert!(!cbork::docs::exec(&input, &blocker.join("out"), false));
}

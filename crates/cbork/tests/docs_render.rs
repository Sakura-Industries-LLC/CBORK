// Copyright (c) 2026 Sakura Industries LLC.
//
// SPDX-License-Identifier: AGPL-3.0-only

//! Fixture tests for whole-file Markdown rendering.
//!
//! Every `.cddl` file under `tests/fixtures/docs/input/` is rendered with
//! [`cbork::docs::render_markdown`] and compared byte-for-byte with the file
//! at the same relative path, extension `md`, under
//! `tests/fixtures/docs/expected/dir/`. Expected files without a matching
//! input fail the test too.

#![allow(clippy::expect_used, reason = "Allowed in tests")]

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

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

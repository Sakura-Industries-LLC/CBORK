// Copyright (c) 2026 Sakura Industries LLC.
//
// SPDX-License-Identifier: AGPL-3.0-only

//! Generic arguments retain the scope of their caller.

#![allow(clippy::expect_used, clippy::unwrap_used, reason = "Allowed in tests")]

use std::process::Command;

#[test]
fn imported_generic_caller_argument_scope() {
    let dir = std::env::temp_dir().join(format!("cbork-generic-scope-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let lib = dir.join("lib.cddl");
    let schema = dir.join("schema.cddl");
    let input = dir.join("input.cbor");
    std::fs::write(&lib, "wrapper<t> = [ t ]\nvalue = tstr\n").unwrap();
    for (argument, definition, bytes, expected) in [
        ("local", "local = uint\n", &[0x81, 0x01][..], true),
        ("local", "local = uint\n", &[0x81, 0x61, b'a'][..], false),
        ("value", "value = uint\n", &[0x81, 0x01][..], true),
        ("value", "value = uint\n", &[0x81, 0x61, b'a'][..], false),
        ("absent", "", &[0x81, 0x01][..], false),
    ] {
        std::fs::write(
            &schema,
            format!(";# import \"lib.cddl\" as lib\nroot = lib.wrapper<{argument}>\n{definition}"),
        )
        .unwrap();
        std::fs::write(&input, bytes).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_cbork"))
            .arg("validate")
            .arg(&schema)
            .arg(&input)
            .output()
            .unwrap();
        assert_eq!(
            output.status.success(),
            expected,
            "stdout: {}\nstderr: {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

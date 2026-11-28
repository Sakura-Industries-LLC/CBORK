// Copyright (c) 2026 Sakura Industries LLC.
//
// SPDX-License-Identifier: AGPL-3.0-only

//! CLI outcomes for bounded map replay.

#![allow(clippy::expect_used, clippy::unwrap_used, reason = "Allowed in tests")]

use std::{fmt::Write as _, process::Command};

#[test]
fn map_replay_cli_inconclusive() {
    let dir = std::env::temp_dir().join(format!("cbork-map-replay-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let schema_path = dir.join("schema.cddl");
    let input_path = dir.join("input.cbor");
    let mut schema = String::from("root = { ");
    for i in 0..15 {
        write!(schema, "g{i}, ").unwrap();
    }
    for i in 0..15 {
        write!(schema, "x{i}: uint, ").unwrap();
    }
    schema.push_str("}\n");
    for i in 0..15 {
        writeln!(schema, "g{i} = ( x{i}: uint // ? y{i}: uint )").unwrap();
    }
    let mut bytes = vec![0xAF];
    for i in 0..15 {
        let key = format!("x{i}");
        bytes.push(0x60 + u8::try_from(key.len()).unwrap());
        bytes.extend_from_slice(key.as_bytes());
        bytes.push(1);
    }
    std::fs::write(&schema_path, schema).unwrap();
    std::fs::write(&input_path, bytes).unwrap();
    for fails in [false, true] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_cbork"));
        command.arg("validate");
        if fails {
            command.arg("--fails");
        }
        let output = command.arg(&schema_path).arg(&input_path).output().unwrap();
        let text = String::from_utf8_lossy(&output.stdout);
        assert!(!output.status.success(), "{text}");
        assert!(
            text.contains("validation inconclusive: map replay resource limit exhausted"),
            "{text}"
        );
        assert!(!text.contains(": OK"), "{text}");
    }
    std::fs::write(&schema_path, "root = uint\n").unwrap();
    for (byte, fails, success) in [
        (1, false, true),
        (1, true, false),
        (0xF5, false, false),
        (0xF5, true, true),
    ] {
        std::fs::write(&input_path, [byte]).unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_cbork"));
        command.arg("validate");
        if fails {
            command.arg("--fails");
        }
        let output = command.arg(&schema_path).arg(&input_path).output().unwrap();
        assert_eq!(
            output.status.success(),
            success,
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

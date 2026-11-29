// Copyright (c) 2026 Sakura Industries LLC.
//
// SPDX-License-Identifier: AGPL-3.0-only

//! CLI behavior for bounded Brotli validation.

#![allow(clippy::expect_used, clippy::unwrap_used, reason = "Allowed in tests")]

use std::{fmt::Write as _, process::Command};

#[test]
fn brotli_cli_inconclusive() {
    let dir = std::env::temp_dir().join(format!("cbork-brotli-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let schema_path = dir.join("schema.cddl");
    let input_path = dir.join("input.cbor");
    let mut schema = String::from("root = r0 / bstr\n");
    let mut item = vec![1];
    for i in (0..33).rev() {
        if i == 32 {
            writeln!(schema, "r{i} = bstr .x-brotli uint").unwrap();
        } else {
            writeln!(schema, "r{i} = bstr .x-brotli r{}", i + 1).unwrap();
        }
        let length = item.len() - 1;
        let mut stream = vec![
            0x0B | u8::try_from((length & 1) << 7).unwrap(),
            u8::try_from(length >> 1).unwrap(),
            0x80,
        ];
        stream.extend_from_slice(&item);
        stream.push(3);
        item = if stream.len() < 24 {
            vec![0x40 + u8::try_from(stream.len()).unwrap()]
        } else {
            vec![0x58, u8::try_from(stream.len()).unwrap()]
        };
        item.extend_from_slice(&stream);
    }
    std::fs::write(&schema_path, schema).unwrap();
    std::fs::write(&input_path, item).unwrap();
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
            text.contains("validation inconclusive: Brotli resource limit exhausted"),
            "{text}"
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

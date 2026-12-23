// Copyright (c) 2024-2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

//! Exercise the native object generator across the MLIR process boundary.

use std::{
    io::Write,
    process::{Command, Stdio},
};

#[test]
fn invariant_invalid_or_unsupported_mlir_produces_no_object() {
    let cases = [
        ("module {", "M0002"),
        ("module {\0}", "M0002"),
        (r#"module { llvm.mlir.global private constant @s("") }"#, "B0002"),
        (r#"module { llvm.mlir.global private constant @s("\FF\00") }"#, "B0002"),
        ("func.func @f(%x: i32) -> i32 { return %x : i32 }", "B0002"),
        ("func.func @f(%x: i64) -> i64 { %y = arith.shli %x, %x : i64 return %y : i64 }", "B0001"),
    ];
    for (source, code) in cases {
        let mut child = Command::new(env!("CARGO_BIN_EXE_zop-codegen"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(source.as_bytes()).unwrap();
        let result = child.wait_with_output().unwrap();
        let error = String::from_utf8_lossy(&result.stderr);
        assert_eq!(result.status.code(), Some(1), "{source}: {error}");
        assert!(error.contains(code), "{source}: {error}");
        assert!(result.stdout.is_empty(), "published an object for {source}");
    }
}

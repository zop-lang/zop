// Copyright (c) 2024-2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

//! Standalone native code generator. The Zop frontend supplies MLIR
//! on stdin and the linker receives one complete object on stdout.

use std::io::{self, Read, Write};

fn main() -> Result<(), String> {
    let mut text = String::new();
    io::stdin().read_to_string(&mut text).map_err(|e| e.to_string())?;
    let object = zop::backend::mlir_object(&text)
        .map_err(|errors| errors.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n"))?;
    io::stdout().write_all(&object).map_err(|e| e.to_string())
}

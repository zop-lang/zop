// Copyright (c) 2024-2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

//! Scalar module declarations shared by JIT and object emission.
//!
//! Borrow the verified blocks until Cranelift has consumed them. Empty
//! regions declare imported runtime functions, never empty definitions.

use melior::ir::BlockRef;

/// Declarations in source order, independent of the linker symbol table.
pub(super) struct Module<'c, 'm> {
    /// Direct calls resolve against this complete list before any body runs.
    pub(super) functions: Vec<Function<'c, 'm>>,
    /// Read-only bytes named by the emitter's address operations.
    pub(super) strings: Vec<(String, &'c std::ffi::CStr)>,
}

/// One scalar function with the bootstrap's word-sized calling convention.
pub(super) struct Function<'c, 'm> {
    /// Unmangled symbol shared by MLIR and the native object.
    pub(super) name: String,
    /// Number of signed 64-bit arguments.
    pub(super) parameter_count: usize,
    /// False for a unit result.
    pub(super) returns_value: bool,
    /// Entry first, followed by blocks in MLIR region order.
    pub(super) blocks: Vec<BlockRef<'c, 'm>>,
}

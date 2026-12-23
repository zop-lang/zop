// Copyright (c) 2024-2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

//! Checked foreign MLIR strings and native just-in-time invocation.
//!
//! Keep length checks and executable pointer casts at their respective ABI boundaries.

#![expect(unsafe_code, reason = "raw MLIR string views and JIT entry points are isolated here")]

use melior::ir::{
    Attribute,
    attribute::{AttributeLike, FlatSymbolRefAttribute},
};

use super::error::{BackendResult, backend_error};

/// Read the complete attribute including a possible final NUL. Melior's
/// string accessor strips that byte and assumes nonempty, valid UTF-8.
pub(super) fn text<'c>(attribute: Attribute<'c>) -> BackendResult<&'c str> {
    let raw = if attribute.is_string() {
        // SAFETY: The string attribute type was checked above.
        unsafe { mlir_sys::mlirStringAttrGetValue(attribute.to_raw()) }
    } else {
        let symbol = FlatSymbolRefAttribute::try_from(attribute)
            .map_err(|e| backend_error("B0002", e.to_string()))?;
        // SAFETY: The typed handle identifies a flat symbol reference.
        unsafe { mlir_sys::mlirFlatSymbolRefAttrGetValue(symbol.to_raw()) }
    };
    if raw.length == 0 {
        return Err(backend_error("B0002", "empty MLIR symbol or data attribute"));
    }
    // SAFETY: The MLIR context owns these immutable bytes for 'c. Its
    // length-delimited, nonempty view does not require a terminator.
    let bytes = unsafe { std::slice::from_raw_parts(raw.data.cast(), raw.length) };
    std::str::from_utf8(bytes).map_err(|error| backend_error("B0002", error.to_string()))
}

/// Invoke executable memory through the bootstrap's scalar calling convention.
///
/// # Safety
///
/// `pointer` must name a live `extern "C"` function emitted by the owning
/// Cranelift module. Its parameters must be exactly `arguments.len()` `i64`
/// values, and its result must be one `i64`.
///
/// # Errors
///
/// Returns a backend diagnostic when the bootstrap does not implement the
/// supplied arity.
pub(super) unsafe fn invoke_i64(pointer: *const u8, arguments: &[i64]) -> BackendResult<i64> {
    match arguments {
        [] => {
            // SAFETY: Cranelift emitted this pointer from a verified `() -> i64` signature,
            // and `JitArtifact` checks the selected function's arity before calling us.
            let function =
                unsafe { std::mem::transmute::<*const u8, extern "C" fn() -> i64>(pointer) };
            Ok(function())
        }
        [first] => {
            // SAFETY: The pointer and arity invariants are established by `JitArtifact`.
            let function =
                unsafe { std::mem::transmute::<*const u8, extern "C" fn(i64) -> i64>(pointer) };
            Ok(function(*first))
        }
        [first, second] => {
            // SAFETY: The pointer and arity invariants are established by `JitArtifact`.
            let function = unsafe {
                std::mem::transmute::<*const u8, extern "C" fn(i64, i64) -> i64>(pointer)
            };
            Ok(function(*first, *second))
        }
        _ => Err(backend_error(
            "B0006",
            "the initial typed JIT invocation API accepts at most two arguments",
        )),
    }
}

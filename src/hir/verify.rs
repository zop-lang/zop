// Copyright (c) 2024-2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

//! Fail-closed verification for typed high-level intermediate representation.
//!
//! The frontend and every target entry call this verifier before consuming HIR.
//! This foundation proves module and signature tables are dense and
//! unambiguous. Body, type, call, and control-flow invariants extend the same
//! boundary in later passes.

use std::collections::HashSet;

use crate::{
    diagnostic::{Diagnostic, Diagnostics, Stage},
    source::Span,
};

use super::{Function, Module};

/// Verify structural invariants required by every typed-HIR consumer.
///
/// # Errors
///
/// Returns the first invalid function or parameter table entry in the module.
pub fn verify(module: &Module) -> Result<(), Diagnostics> {
    let mut names = HashSet::with_capacity(module.functions.len());
    for (index, function) in module.functions.iter().enumerate() {
        if function.id.0 != index {
            return invalid(
                "H0001",
                "function identity does not match its module slot",
                function.span,
            );
        }
        if !names.insert(&function.name) {
            return invalid("H0001", "function name is not unique", function.span);
        }
        verify_parameters(function)?;
    }
    Ok(())
}

fn verify_parameters(function: &Function) -> Result<(), Diagnostics> {
    let mut names = HashSet::with_capacity(function.parameters.len());
    for (index, parameter) in function.parameters.iter().enumerate() {
        if parameter.id.0 != index {
            return invalid(
                "H0002",
                "parameter identity does not match its signature slot",
                parameter.span,
            );
        }
        if !names.insert(&parameter.name) {
            return invalid("H0002", "parameter name is not unique", parameter.span);
        }
    }
    Ok(())
}

fn invalid<T>(code: &'static str, message: &str, span: Span) -> Result<T, Diagnostics> {
    Err(vec![Diagnostic::new(Stage::Verify, code, message, span)])
}

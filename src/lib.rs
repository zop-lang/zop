// Copyright (c) 2024-2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

//! Rust bootstrap compiler for the Zop programming language.
//!
//! The crate exposes phase-specific lexer, syntax, frontend, intermediate
//! representation, layout-reference, and backend modules. Unsupported language
//! features return structured diagnostics before entering a weaker compiler path.

#![warn(unsafe_code)]

pub mod backend;
pub mod diagnostic;
pub mod frontend;
pub mod hir;
pub mod layout;
pub mod lexer;
pub mod mlir;
pub mod source;
pub mod syntax;

// Copyright (c) 2024-2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

//! Typed high-level intermediate representation.
//!
//! The frontend constructs and verifies this form before lowering consumes it.

mod types;
mod verify;

pub use types::{
    BinaryOperator, Block, CallArgument, Expression, ExpressionKind, Function, FunctionId,
    FunctionKind, LocalId, Module, Parameter, ParameterId, ParameterMode, Type, UnaryOperator,
};
pub use verify::verify;

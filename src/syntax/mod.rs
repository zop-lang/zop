// Copyright (c) 2024-2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

//! Surface syntax and parsing.
//!
//! The frontend consumes this lossless-enough structure for name and type checking.

mod ast;
mod expression;
mod parser;

pub use ast::{
    Argument, BinaryOperator, Block, CatchArm, Dimension, Expression, ExpressionKind, FailureType,
    Function, FunctionKind, Import, Module, Parameter, ParameterMode, Pattern, TypeBody, TypeDecl,
    TypeExpression, UnaryOperator,
};
pub use parser::parse;

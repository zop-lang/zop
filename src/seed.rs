// Copyright (c) 2024 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

//! Stage zero for the experimental self-hosted compiler.
//!
//! Only the checked-in compiler needs this translation. The ordinary Rust
//! parser owns its syntax. The host C compiler resolves types and calls.
//! Subsequent stages read Zop source without linking this module.

use std::collections::HashSet;

use zop::syntax::{
    self, BinaryOperator as B, Block, Expression, ExpressionKind as E, Function, UnaryOperator,
};

/// Emit the embedded compiler, with declarations before mutually recursive definitions.
pub(super) fn emit() -> Result<String, String> {
    let module = syntax::parse(include_str!("../bootstrap/compiler.zop"))
        .map_err(super::format_diagnostics)?;
    let mut out = String::from("#include \"zop.h\"\n");
    for function in &module.functions {
        out.push_str(&signature(function)?);
        out.push_str(";\n");
    }
    for function in &module.functions {
        out.push_str(&signature(function)?);
        let locals = function.parameters.iter().map(|p| p.name.clone()).collect();
        block(&mut out, &function.body, locals)?;
    }
    Ok(out)
}

fn signature(function: &Function) -> Result<String, String> {
    if function.kind != syntax::FunctionKind::Host || function.failure != syntax::FailureType::None
    {
        return Err(format!("unsupported seed declaration {}", function.name));
    }
    let mut params = Vec::new();
    for p in &function.parameters {
        if p.mode != syntax::ParameterMode::Borrow {
            return Err(format!("unsupported seed parameter {}", p.name));
        }
        params.push(format!("{} v_{}", type_name(&p.ty)?, p.name));
    }
    if params.is_empty() {
        params.push("void".into());
    }
    let result = function.return_type.as_ref().map(type_name).transpose()?.unwrap_or("void");
    Ok(format!("{result} z_{}({})", function.name, params.join(", ")))
}

fn type_name(ty: &syntax::TypeExpression) -> Result<&str, String> {
    if ty.dimensions.is_empty() {
        match ty.name.as_str() {
            "i64" => return Ok("z_i64"),
            "str" => return Ok("z_str"),
            "bool" => return Ok("z_bool"),
            "Cell" => return Ok("z_Cell"),
            "Map" => return Ok("z_Map"),
            _ => {}
        }
    }
    Err(format!("unsupported seed type {}", ty.name))
}

fn block(out: &mut String, body: &Block, mut locals: HashSet<String>) -> Result<(), String> {
    out.push_str(" {\n");
    for statement in &body.expressions {
        match &statement.kind {
            E::If { condition, then_block, else_block } => {
                out.push_str(&format!("if ({})", expr(condition)?));
                block(out, then_block, locals.clone())?;
                if let Some(otherwise) = else_block {
                    out.push_str("else");
                    block(out, otherwise, locals.clone())?;
                }
            }
            E::While { condition, body } => {
                out.push_str(&format!("while ({})", expr(condition)?));
                block(out, body, locals.clone())?;
            }
            E::Return(value) => {
                out.push_str("return ");
                if let Some(value) = value {
                    out.push_str(&expr(value)?);
                }
                out.push_str(";\n");
            }
            E::Assign { target, value } => {
                let E::Name(name) = &target.kind else { return Err("expected a local".into()) };
                if locals.insert(name.clone()) {
                    out.push_str("__auto_type ");
                }
                out.push_str(&format!("v_{name} = {};\n", expr(value)?));
            }
            _ => out.push_str(&format!("{};\n", expr(statement)?)),
        }
    }
    out.push_str("}\n");
    Ok(())
}

fn expr(node: &Expression) -> Result<String, String> {
    match &node.kind {
        E::Integer(n) => Ok(format!("INT64_C({})", i64::try_from(*n).map_err(|e| e.to_string())?)),
        E::Bool(b) => Ok(b.to_string()),
        E::Name(name) => Ok(format!("v_{name}")),
        E::String(s) if s.is_ascii() => Ok(format!("Z_LIT(\"{}\")", s.escape_default())),
        E::Unary { operator, operand } => {
            let op = match operator {
                UnaryOperator::Negative => "-",
                UnaryOperator::Positive => "+",
                UnaryOperator::Not => "!",
            };
            Ok(format!("({op}{})", expr(operand)?))
        }
        E::Binary { left, operator, right } => {
            let op = match operator {
                B::Add => "+",
                B::Subtract => "-",
                B::Multiply => "*",
                B::Equal => "==",
                B::NotEqual => "!=",
                B::Less => "<",
                B::Greater => ">",
                B::LessEqual => "<=",
                B::GreaterEqual => ">=",
                B::And => "&&",
                B::Or => "||",
                _ => return Err(format!("unsupported seed operator {operator:?}")),
            };
            Ok(format!("({} {op} {})", expr(left)?, expr(right)?))
        }
        E::Call { callee, arguments } => {
            let E::Name(name) = &callee.kind else { return Err("expected a function".into()) };
            let mut args = Vec::new();
            for arg in arguments {
                if arg.label.is_some() {
                    return Err("expected a positional argument".into());
                }
                args.push(expr(&arg.value)?);
            }
            Ok(format!("z_{name}({})", args.join(", ")))
        }
        _ => Err(format!("unsupported seed expression at {:?}", node.span)),
    }
}

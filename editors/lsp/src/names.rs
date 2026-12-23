// Copyright (c) 2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

//! Bind names from parsed syntax without invoking lowering or evaluating code.
//!
//! 1. Index top-level names before visiting bodies, so forward calls work.
//! 2. Introduce function parameters and block locals at their declaration sites.
//! 3. Link uses to those same token indices for highlighting and navigation.

use crate::{
    document::Document,
    source::Span,
    syntax::{Block, Expression, ExpressionKind as E, Module, TypeBody},
};
use lsp_types::{DocumentSymbol, SemanticTokenType as Role, SymbolKind};
use std::collections::HashMap;

/// Lexically visible declaration tokens keyed by spelling.
type Scope = HashMap<String, usize>;

pub(crate) fn resolve(doc: &mut Document, module: &Module) {
    let mut globals = Scope::new();
    for import in &module.imports {
        let first = doc.first(import.span);
        let segments = import.module.split('.').count();
        for mark in &mut doc.marks[first + 1..=first + segments] {
            mark.role = Role::NAMESPACE;
        }
        for (i, name) in import.names.iter().enumerate() {
            let index = first + segments + 2 + i;
            // Bundled names must never resolve to a shadowing sibling.
            if segments == 1 && import.module != "math" {
                doc.imports.insert(index, import.module.clone());
            }
            doc.declare(index, Role::FUNCTION);
            globals.insert(name.clone(), index);
        }
    }
    for ty in &module.types {
        let kind = match ty.body {
            TypeBody::Cases(_) => SymbolKind::ENUM,
            TypeBody::Record(_) => SymbolKind::STRUCT,
            TypeBody::Distinct => SymbolKind::CLASS,
        };
        doc.global(&mut globals, ty.span, &ty.name, Role::TYPE, kind);
    }
    for function in &module.functions {
        doc.global(
            &mut globals,
            function.span,
            &function.name,
            Role::FUNCTION,
            SymbolKind::FUNCTION,
        );
    }
    doc.symbols.sort_by_key(|s| s.range.start);
    for ty in &module.types {
        let mut cursor = doc.first(ty.span) + 2;
        // Comments are editor tokens, but never part of the parser's member list.
        let mut next = || {
            while doc.marks[cursor].role == Role::COMMENT {
                cursor += 1;
            }
            cursor += 1;
            cursor - 1
        };
        let pairs = match &ty.body {
            TypeBody::Cases(cases) => cases.len(),
            TypeBody::Record(fields) => fields.len(),
            TypeBody::Distinct => 1,
        };
        let members: Vec<_> = (0..pairs).map(|_| (next(), next())).collect();
        for (key, value) in members {
            match ty.body {
                TypeBody::Record(_) => {
                    doc.declare(key, Role::PROPERTY);
                    doc.reference(value, &globals, Role::TYPE);
                }
                TypeBody::Cases(_) => {
                    doc.declare(value, Role::ENUM_MEMBER);
                    let case = doc.marks[value].span;
                    // A qualified spelling cannot collide with a bare identifier.
                    globals
                        .insert(format!("{}.{}", ty.name, &doc.text[case.start..case.end]), value);
                }
                TypeBody::Distinct => doc.reference(value, &globals, Role::TYPE),
            }
        }
    }
    for function in &module.functions {
        let mut scope = Scope::new();
        for param in &function.parameters {
            let i = doc.named(param.span, &param.name);
            doc.declare(i, Role::PARAMETER);
            scope.insert(param.name.clone(), i);
            doc.reference(doc.first(param.ty.span), &globals, Role::TYPE);
        }
        if let Some(ty) = &function.return_type {
            doc.reference(doc.first(ty.span), &globals, Role::TYPE);
        }
        doc.block(&function.body, &globals, scope);
    }
}

impl Document {
    fn first(&self, span: Span) -> usize {
        self.marks.partition_point(|m| m.span.start < span.start)
    }

    fn named(&self, span: Span, name: &str) -> usize {
        let i = self.first(span);
        i + self.marks[i..]
            .iter()
            .position(|m| self.text[m.span.start..m.span.end] == *name)
            .expect("parsed name has a source token")
    }

    fn global(&mut self, scope: &mut Scope, span: Span, name: &str, role: Role, kind: SymbolKind) {
        let index = self.first(span) + 1;
        self.declare(index, role);
        scope.insert(name.into(), index);
        #[allow(deprecated)] // The protocol struct still requires an explicit deprecated field.
        self.symbols.push(DocumentSymbol {
            name: name.into(),
            kind,
            range: self.range(span),
            selection_range: self.range(self.marks[index].span),
            detail: None,
            tags: None,
            deprecated: None,
            children: None,
        });
    }

    fn declare(&mut self, index: usize, role: Role) {
        self.marks[index].role = role;
        self.marks[index].binding = Some(index);
    }

    fn reference(&mut self, index: usize, scope: &Scope, role: Role) {
        let span = self.marks[index].span;
        let target = scope.get(&self.text[span.start..span.end]).copied();
        self.marks[index].binding = target;
        self.marks[index].role = target.map_or(role, |i| self.marks[i].role.clone());
    }

    fn block(&mut self, block: &Block, globals: &Scope, mut scope: Scope) {
        for expression in &block.expressions {
            self.visit(expression, globals, &mut scope);
        }
    }

    fn visit(&mut self, expr: &Expression, globals: &Scope, scope: &mut Scope) {
        match &expr.kind {
            E::Name(name) => {
                let i = self.named(expr.span, name);
                self.reference(
                    i,
                    if scope.contains_key(name) { scope } else { globals },
                    Role::VARIABLE,
                );
            }
            E::Assign { target, value } => {
                self.visit(value, globals, scope);
                if let E::Name(name) = &target.kind
                    && !scope.contains_key(name)
                {
                    let i = self.named(target.span, name);
                    self.declare(i, Role::VARIABLE);
                    scope.insert(name.clone(), i);
                } else {
                    self.visit(target, globals, scope);
                }
            }
            E::Unary { operand, .. }
            | E::Fail(operand)
            | E::Try(operand)
            | E::Return(Some(operand)) => self.visit(operand, globals, scope),
            E::Binary { left, right, .. } => {
                self.visit(left, globals, scope);
                self.visit(right, globals, scope);
            }
            E::Member { object, name } => {
                self.visit(object, globals, scope);
                let i = self.named(Span::new(object.span.end, expr.span.end), name);
                if let E::Name(ty) = &object.kind
                    && self.marks[self.named(object.span, ty)].role == Role::TYPE
                {
                    self.marks[i].role = Role::ENUM_MEMBER;
                    self.marks[i].binding = globals.get(&format!("{ty}.{name}")).copied();
                } else {
                    self.marks[i].role = Role::PROPERTY;
                }
            }
            E::Call { callee, arguments } => {
                if let E::Name(name) = &callee.kind {
                    self.reference(self.named(callee.span, name), globals, Role::FUNCTION);
                } else {
                    self.visit(callee, globals, scope);
                }
                for arg in arguments {
                    if arg.label.is_some() {
                        let i = self.first(arg.span);
                        self.marks[i].role = Role::PARAMETER;
                    }
                    self.visit(&arg.value, globals, scope);
                }
            }
            E::If { condition, then_block, else_block } => {
                self.visit(condition, globals, scope);
                self.block(then_block, globals, scope.clone());
                if let Some(block) = else_block {
                    self.block(block, globals, scope.clone());
                }
            }
            E::While { condition, body } => {
                self.visit(condition, globals, scope);
                self.block(body, globals, scope.clone());
            }
            E::Catch { expression, arms } => {
                self.visit(expression, globals, scope);
                for arm in arms {
                    self.block(&arm.body, globals, scope.clone());
                }
            }
            E::Integer(_) | E::Float(_) | E::Bool(_) | E::String(_) | E::Return(None) => {}
        }
    }
}

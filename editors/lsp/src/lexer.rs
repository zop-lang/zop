// Copyright (c) 2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

//! The compiler's raw lexer retains comments and valid tokens around errors.
//! The parser consumes the same lexer through its layout-aware entry point.

use logos::Logos;
use lsp_types::{SemanticTokenModifier, SemanticTokenType as Role, SemanticTokensLegend};
use raw::RawToken as R;

use crate::source::Span;

#[path = "../../../src/lexer/layout.rs"]
mod layout;
#[path = "../../../src/lexer/raw.rs"]
mod raw;
#[path = "../../../src/lexer/token.rs"]
mod token;

// The self-hosted frontend spells integer division `//`. The seed parser's
// multiplicative production consumes one Slash. Pair only adjacent slash tokens
// at that boundary, preserving the original byte ranges of all other tokens.
pub(crate) fn lex(text: &str) -> Result<Vec<Token>, crate::diagnostic::Diagnostics> {
    let mut tokens = layout::lex(text)?;
    tokens.dedup_by(|next, prev| {
        if prev.kind == TokenKind::Slash
            && next.kind == TokenKind::Slash
            && prev.span.end == next.span.start
            && prev.span.end - prev.span.start == 1
        {
            prev.span.end = next.span.end;
            return true;
        }
        false
    });
    Ok(tokens)
}
pub(crate) use token::{Token, TokenKind};

pub(crate) const ROLES: &[Role] = &[
    Role::KEYWORD,
    Role::TYPE,
    Role::FUNCTION,
    Role::PARAMETER,
    Role::VARIABLE,
    Role::PROPERTY,
    Role::ENUM_MEMBER,
    Role::NUMBER,
    Role::STRING,
    Role::COMMENT,
    Role::OPERATOR,
];

pub(crate) fn legend() -> SemanticTokensLegend {
    SemanticTokensLegend {
        token_types: ROLES.to_vec(),
        token_modifiers: vec![
            SemanticTokenModifier::DECLARATION,
            SemanticTokenModifier::DOCUMENTATION,
        ],
    }
}

/// A single nonempty source token. Its index is stable for one document revision.
pub(crate) struct Highlight {
    /// Compiler byte range before projection to editor coordinates.
    pub(crate) span: Span,
    /// Lexical class, refined by the syntax tree after parsing succeeds.
    pub(crate) role: Role,
    /// Index of this name's declaration, including self for definitions.
    pub(crate) binding: Option<usize>,
}

pub(crate) fn highlights(text: &str) -> Vec<Highlight> {
    R::lexer(text)
        .spanned()
        .filter_map(|(raw, range)| {
            let role = match raw {
                Ok(
                    R::Whitespace
                    | R::Newline
                    | R::LParen
                    | R::RParen
                    | R::LBracket
                    | R::RBracket
                    | R::LBrace
                    | R::RBrace
                    | R::Comma
                    | R::Colon
                    | R::Dot,
                ) => return None,
                Ok(R::Comment) => Role::COMMENT,
                Ok(R::String) => Role::STRING,
                Err(()) if text[range.clone()].starts_with('"') => Role::STRING,
                Err(()) => return None,
                Ok(R::Integer | R::Float) => Role::NUMBER,
                Ok(R::Identifier) => match &text[range.clone()] {
                    "type" | "case" | "distinct" => Role::KEYWORD,
                    _ => Role::VARIABLE,
                },
                Ok(
                    R::Plus
                    | R::Minus
                    | R::Star
                    | R::Slash
                    | R::Percent
                    | R::At
                    | R::Equal
                    | R::EqualEqual
                    | R::BangEqual
                    | R::Less
                    | R::LessEqual
                    | R::Greater
                    | R::GreaterEqual
                    | R::Arrow,
                ) => Role::OPERATOR,
                Ok(_) => Role::KEYWORD,
            };
            Some(Highlight { span: range.into(), role, binding: None })
        })
        .collect()
}

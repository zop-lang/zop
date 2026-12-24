// Copyright (c) 2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

//! One version of an editor buffer. Project compiler byte spans to UTF-16
//! here so diagnostics, tokens, navigation and the outline agree on positions.

use std::collections::HashMap;

use line_index::{LineIndex, WideEncoding};
use lsp_types::{DocumentSymbol, Position, Range, SemanticToken, SemanticTokens, Uri};
use serde_json::{Value, json};

use crate::{
    lexer::{self, Highlight, ROLES},
    names,
    source::Span,
    syntax,
};

/// The server replaces a document atomically on each accepted full change.
pub(crate) struct Document {
    /// Strictly increasing while this URI remains open.
    pub(crate) version: i32,
    /// Editor text, never loaded from the URI.
    pub(crate) text: String,
    /// Offset map built from the same source as the token stream.
    lines: LineIndex,
    /// Nonoverlapping tokens ordered by source offset.
    pub(crate) marks: Vec<Highlight>,
    /// Local binding token to sibling module, scoped to this document version.
    pub(crate) imports: HashMap<usize, String>,
    /// Top-level declarations in source order.
    pub(crate) symbols: Vec<DocumentSymbol>,
}

impl Document {
    pub(crate) fn new(text: String, version: i32) -> (Self, Vec<Value>) {
        let mut doc = Self {
            version,
            lines: LineIndex::new(&text),
            marks: lexer::highlights(&text),
            text,
            imports: HashMap::new(),
            symbols: Vec::new(),
        };
        let diagnostics = match syntax::parse(&doc.text) {
            Ok(module) => {
                names::resolve(&mut doc, &module);
                Vec::new()
            }
            Err(errors) => errors
                .into_iter()
                .map(|error| {
                    json!({
                        "range":doc.range(error.span),"severity":1,"code":error.code,
                        "source":"zop","message":error.message
                    })
                })
                .collect(),
        };
        (doc, diagnostics)
    }

    pub(crate) fn range(&self, span: Span) -> Range {
        let at = |byte: usize| {
            let pos = self.lines.line_col((byte as u32).into());
            let wide = self.lines.to_wide(WideEncoding::Utf16, pos).expect("valid source offset");
            Position::new(wide.line, wide.col)
        };
        Range::new(at(span.start), at(span.end))
    }

    pub(crate) fn tokens(&self) -> SemanticTokens {
        let mut previous = Position::default();
        let mut data = Vec::with_capacity(self.marks.len());
        for (index, mark) in self.marks.iter().enumerate() {
            let token_type =
                ROLES.iter().position(|role| role == &mark.role).expect("registered token role")
                    as u32;
            let mut modifiers = u32::from(mark.binding == Some(index));
            if self.text[mark.span.start..mark.span.end].starts_with("##") {
                modifiers |= 2;
            }
            // A quote mid-edit may eat several lines. LSP clients need single-line tokens.
            let mut start = mark.span.start;
            for part in self.text[start..mark.span.end].split_inclusive('\n') {
                let end = start + part.trim_end_matches(['\n', '\r']).len();
                if start != end {
                    let range = self.range(Span::new(start, end));
                    let delta_line = range.start.line - previous.line;
                    data.push(SemanticToken {
                        delta_line,
                        delta_start: range.start.character
                            - if delta_line == 0 { previous.character } else { 0 },
                        length: range.end.character - range.start.character,
                        token_type,
                        token_modifiers_bitset: modifiers,
                    });
                    previous = range.start;
                }
                start += part.len();
            }
        }
        SemanticTokens { result_id: Some(self.version.to_string()), data }
    }

    pub(crate) fn lookup(
        &self,
        pos: Position,
        uri: &Uri,
        hover: bool,
        buffers: &crate::Buffers,
    ) -> Value {
        let index = self.marks.partition_point(|m| self.range(m.span).end <= pos);
        let Some(mark) = self.marks.get(index).filter(|m| self.range(m.span).start <= pos) else {
            return Value::Null;
        };
        let Some(target) = mark.binding else { return Value::Null };
        let span = self.marks[target].span;
        // Resolve at request time. A sibling can change or close without
        // a change to the importing buffer. Never read the filesystem.
        let mut document = self;
        let mut target_uri = uri.as_str();
        let mut range = self.range(span);
        if let Some(module) = self.imports.get(&target)
            && let Some((directory, _)) = uri.as_str().rsplit_once('/')
            && let Some((key, sibling)) =
                buffers.get_key_value(&format!("{directory}/{module}.zop"))
        {
            let name = &self.text[span.start..span.end];
            let Some(symbol) = sibling.symbols.iter().find(|s| s.name == name) else {
                return Value::Null;
            };
            document = sibling;
            target_uri = key;
            range = symbol.selection_range;
        }
        if !hover {
            return json!({"uri":target_uri,"range":range});
        }
        let value = document.text.lines().nth(range.start.line as usize).map(str::trim);
        json!({"contents":{"kind":"plaintext","value":value},"range":self.range(mark.span)})
    }
}

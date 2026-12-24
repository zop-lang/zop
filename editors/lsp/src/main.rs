// Copyright (c) 2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

//! Zop Language Server Protocol adapter. Stdio messages select an immutable
//! editor revision. Only client-supplied text enters the compiler's syntax stage.

use std::{collections::HashMap, error::Error};

use lsp_server::{Connection, ErrorCode, Message, Notification, Request, Response};
use lsp_types::{
    DidChangeTextDocumentParams, DidCloseTextDocumentParams, DidOpenTextDocumentParams,
    TextDocumentIdentifier,
};
use serde_json::{from_value, json};

use document::Document;

// Share only the compiler's syntax stages. Building this executable needs no LLVM.
#[expect(dead_code, reason = "diagnostics also covers the backend")]
#[path = "../../../src/diagnostic.rs"]
mod diagnostic;
mod document;
mod lexer;
mod names;
#[path = "../../../src/source.rs"]
mod source;
#[path = "../../../src/syntax/mod.rs"]
mod syntax;

/// Open buffers indexed by the exact URI supplied at didOpen.
type Buffers = HashMap<String, Document>;

fn main() -> Result<(), Box<dyn Error>> {
    let (connection, threads) = Connection::stdio();
    connection.initialize(json!({
        "positionEncoding":"utf-16",
        "textDocumentSync":{"openClose":true,"change":1},
        "semanticTokensProvider":{"legend":lexer::legend(),"full":true},
        "documentSymbolProvider":true,
        "definitionProvider":true,
        "hoverProvider":true
    }))?;
    let mut buffers = Buffers::new();
    for message in &connection.receiver {
        match message {
            Message::Request(req) => {
                if connection.handle_shutdown(&req)? {
                    break;
                }
                connection.sender.send(request(req, &buffers).into())?;
            }
            Message::Notification(note) => match update(note, &mut buffers) {
                Ok(Some(diagnostics)) => connection.sender.send(diagnostics.into())?,
                Ok(None) => {}
                Err(error) => eprintln!("zop-lsp: {error}"),
            },
            Message::Response(_) => {}
        }
    }
    drop(connection);
    threads.join()?;
    Ok(())
}

fn update(
    note: Notification,
    buffers: &mut Buffers,
) -> Result<Option<Notification>, Box<dyn Error>> {
    let (uri, version, text) = match note.method.as_str() {
        "textDocument/didOpen" => {
            let item = from_value::<DidOpenTextDocumentParams>(note.params)?.text_document;
            (item.uri, item.version, item.text)
        }
        "textDocument/didChange" => {
            let changes = from_value::<DidChangeTextDocumentParams>(note.params)?;
            let item = changes.text_document;
            let current = buffers.get(item.uri.as_str()).ok_or("change for unopened document")?;
            if item.version <= current.version {
                return Ok(None);
            }
            if changes.content_changes.iter().any(|change| change.range.is_some()) {
                return Err("expected full document changes".into());
            }
            let change = changes.content_changes.into_iter().next_back().ok_or("missing change")?;
            (item.uri, item.version, change.text)
        }
        "textDocument/didClose" => {
            let uri = from_value::<DidCloseTextDocumentParams>(note.params)?.text_document.uri;
            buffers.remove(uri.as_str());
            return Ok(Some(Notification::new(
                "textDocument/publishDiagnostics".into(),
                json!({"uri":uri,"diagnostics":[]}),
            )));
        }
        _ => return Ok(None),
    };
    let (doc, diagnostics) = Document::new(text, version);
    let note = Notification::new(
        "textDocument/publishDiagnostics".into(),
        json!({"uri":uri,"version":version,"diagnostics":diagnostics}),
    );
    buffers.insert(uri.as_str().to_owned(), doc);
    Ok(Some(note))
}

fn request(req: Request, buffers: &Buffers) -> Response {
    let method = req.method.as_str();
    if !matches!(
        method,
        "textDocument/semanticTokens/full"
            | "textDocument/documentSymbol"
            | "textDocument/definition"
            | "textDocument/hover"
    ) {
        return Response::new_err(req.id, ErrorCode::MethodNotFound as i32, req.method);
    }
    let invalid =
        |msg: &str| Response::new_err(req.id.clone(), ErrorCode::InvalidParams as i32, msg.into());
    let Ok(item) = from_value::<TextDocumentIdentifier>(req.params["textDocument"].clone()) else {
        return invalid("missing document URI");
    };
    let Some(doc) = buffers.get(item.uri.as_str()) else {
        return invalid("document is not open");
    };
    let value = match method {
        "textDocument/semanticTokens/full" => json!(doc.tokens()),
        "textDocument/documentSymbol" => json!(doc.symbols),
        _ => {
            let Ok(pos) = from_value(req.params["position"].clone()) else {
                return invalid("missing document position");
            };
            doc.lookup(pos, &item.uri, method == "textDocument/hover", buffers)
        }
    };
    Response::new_ok(req.id, value)
}

// Copyright (c) 2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

//! Exercise the shipped binary on complete Language Server Protocol sessions.
//! Every assertion uses wire positions and identities, never private compiler state.

use lsp_server::Message;
use serde_json::{Value, json};
use std::{
    io::BufReader,
    process::{Command, Stdio},
};

const URI: &str = "file:///never-read.zop";

fn session(messages: Vec<Value>) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_zop-lsp"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let mut responses = Vec::new();
    for value in [
        json!({"method":"initialize","id":1,"params":{"capabilities":{}}}),
        json!({"method":"initialized","params":{}}),
    ]
    .into_iter()
    .chain(messages)
    .chain([json!({"method":"shutdown","id":99}), json!({"method":"exit"})])
    {
        let message: Message = serde_json::from_value(value).unwrap();
        message.write(&mut input).unwrap();
        if matches!(message, Message::Notification(ref n) if n.method == "initialized" || n.method == "exit")
        {
            continue;
        }
        let reply = Message::read(&mut output).unwrap().unwrap();
        responses.push(serde_json::to_value(reply).unwrap());
    }
    assert!(child.wait().unwrap().success());
    assert_eq!(responses.pop().unwrap(), json!({"id":99,"result":null}));
    responses
}

fn open(text: &str) -> Value {
    json!({"method":"textDocument/didOpen","params":{"textDocument":{
        "uri":URI,"languageId":"zop","version":1,"text":text
    }}})
}

fn request(method: &str, line: u32, character: u32) -> Value {
    json!({"method":format!("textDocument/{method}"),"id":2,"params":{
        "textDocument":{"uri":URI},"position":{"line":line,"character":character}
    }})
}

#[test]
fn invariant_bootstrap_sources_and_examples_have_clean_syntax_and_navigable_symbols() {
    for source in [
        include_str!("../../../bootstrap/compiler.zop"),
        include_str!("../../../bootstrap/runtime.zop"),
        include_str!("../../../bootstrap/driver.zop"),
        include_str!("../../../bootstrap/bootstrap.zop"),
        include_str!("../../../bootstrap/interpreter.zop"),
        include_str!("../../../bootstrap/arm64.zop"),
        include_str!("../../../bootstrap/tape.zop"),
        include_str!("../../../examples/answer.zop"),
        include_str!("../../../examples/hello.zop"),
        include_str!("../../../examples/geometry/main.zop"),
        include_str!("../../../examples/geometry/move.zop"),
        include_str!("../../../examples/geometry/point.zop"),
        include_str!("../../../examples/library.zop"),
        include_str!("../../../bootstrap/core.text.zop"),
        include_str!("../../../bootstrap/files.zop"),
        include_str!("../../../bootstrap/math.zop"),
        include_str!("../../../bootstrap/std.io.zop"),
        include_str!("../../../bootstrap/std.mem.zop"),
        include_str!("../../../examples/imports/main.zop"),
        include_str!("../../../examples/imports/greetings.zop"),
        include_str!("../../../examples/fibonacci.zop"),
        include_str!("../../../examples/records.zop"),
    ] {
        let out = session(vec![
            open(source),
            request("semanticTokens/full", 0, 0),
            request("documentSymbol", 0, 0),
        ]);
        assert_eq!(out[1]["params"]["diagnostics"], json!([]));
        let data = out[2]["result"]["data"].as_array().unwrap();
        assert!(data.len() > 50 && data.len().is_multiple_of(5));
        assert!(out[3]["result"].as_array().unwrap().iter().any(|s| s["kind"] == 12));
    }
}

#[test]
fn invariant_scopes_unicode_and_edits_share_one_version() {
    let source = "## 🦀\r\nfn first x: str -> str\r\n    return second(\"🦀\", x)\r\nfn second a: str, x: str -> str\r\n    return x\r\n";
    let out = session(vec![
        open(source),
        request("semanticTokens/full", 0, 0),
        request("definition", 2, 12),
        request("definition", 2, 24),
        request("hover", 2, 12),
        request("definition", 4, 11),
        json!({"method":"textDocument/didChange","params":{"textDocument":{"uri":URI,"version":2},
            "contentChanges":[{"text":"fn broken -> i64\n    return (\n"}]}}),
        request("semanticTokens/full", 0, 0),
        request("definition", 2, 12),
        json!({"method":"textDocument/didClose","params":{"textDocument":{"uri":URI}}}),
        request("semanticTokens/full", 0, 0),
        request("unknown", 0, 0),
    ]);
    assert_eq!(out[1]["params"]["diagnostics"], json!([]));
    let legend = &out[0]["result"]["capabilities"]["semanticTokensProvider"]["legend"];
    let mut line = 0;
    let mut col = 0;
    let mut roles = Vec::new();
    for t in out[2]["result"]["data"].as_array().unwrap().chunks_exact(5) {
        let dy = t[0].as_u64().unwrap();
        line += dy;
        col = if dy == 0 { col } else { 0 } + t[1].as_u64().unwrap();
        roles.push((
            line,
            col,
            t[2].as_u64().unwrap(),
            legend["tokenTypes"][t[3].as_u64().unwrap() as usize].as_str().unwrap(),
            t[4].as_u64().unwrap(),
        ));
    }
    assert!(roles.contains(&(0, 0, 5, "comment", 2)));
    assert!(roles.contains(&(1, 3, 5, "function", 1)));
    assert!(roles.contains(&(2, 11, 6, "function", 0)));
    assert!(roles.contains(&(2, 24, 1, "parameter", 0)));
    assert_eq!(out[3]["result"]["range"]["start"], json!({"line":3,"character":3}));
    assert_eq!(out[4]["result"]["range"]["start"], json!({"line":1,"character":9}));
    assert_eq!(out[5]["result"]["contents"]["value"], "fn second a: str, x: str -> str");
    assert_eq!(out[6]["result"]["range"]["start"], json!({"line":3,"character":18}));
    assert_eq!(out[7]["params"]["version"], 2);
    assert!(out[7]["params"]["diagnostics"][0]["code"].as_str().unwrap().starts_with('L'));
    assert!(!out[8]["result"]["data"].as_array().unwrap().is_empty());
    assert!(out[9]["result"].is_null());
    assert_eq!(out[10]["params"]["diagnostics"], json!([]));
    assert_eq!(out[11]["error"]["code"], -32602);
    assert_eq!(out[12]["error"]["code"], -32601);
}

#[test]
fn invariant_qualified_case_names_resolve_in_their_own_type() {
    let source = "type First\n    case Both\ntype Second\n    # Same spelling\n    case Both\nfn choose -> Second\n    Second.Both\n";
    let out = session(vec![
        open(source),
        request("definition", 6, 4),
        request("definition", 6, 11),
        request("hover", 6, 12),
    ]);
    assert_eq!(out[1]["params"]["diagnostics"], json!([]));
    assert_eq!(out[2]["result"]["range"]["start"], json!({"line":2,"character":5}));
    assert_eq!(out[3]["result"]["range"]["start"], json!({"line":4,"character":9}));
    assert_eq!(out[4]["result"]["contents"]["value"], "case Both");
}

#[test]
fn invariant_imported_calls_point_to_the_local_binding() {
    let out = session(vec![
        open(include_str!("../../../examples/imports/main.zop")),
        request("definition", 3, 5),
        request("hover", 3, 5),
    ]);
    assert_eq!(out[1]["params"]["diagnostics"], json!([]));
    assert_eq!(out[2]["result"]["range"]["start"], json!({"line":0,"character":22}));
    assert_eq!(out[3]["result"]["contents"]["value"], "from greetings import greet");
}

#[test]
fn invariant_definition_follows_only_the_open_sibling_module() {
    let mut sibling = open("fn twice x: i64 -> i64\n    x * 2\n");
    sibling["params"]["textDocument"]["uri"] = json!("file:///helper.zop");
    let out = session(vec![
        open("from helper import twice\n\nfn main -> i64\n    twice 21\n"),
        sibling,
        request("definition", 3, 5),
        request("hover", 3, 5),
    ]);
    assert_eq!(out[3]["result"]["uri"], "file:///helper.zop");
    assert_eq!(out[3]["result"]["range"]["start"], json!({"line":0,"character":3}));
    assert_eq!(out[4]["result"]["contents"]["value"], "fn twice x: i64 -> i64");
}

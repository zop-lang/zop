# zop-lsp

Start `zop-lsp` over stdio for files matching `*.zop` with language ID
`zop`. The [VS Code](../vscode) extension bundles the executable and the
[Neovim](../neovim) plugin finds it on `PATH`.

Build from the repository root with Rust 1.95. This crate shares the Rust
bootstrap lexer and parser. It needs no LLVM, MLIR or installed Zop compiler.

```sh
cargo build --locked --release --manifest-path editors/lsp/Cargo.toml
cargo test --locked --manifest-path editors/lsp/Cargo.toml --test protocol
```

The executable is in `editors/lsp/target/release/` unless Cargo uses a
custom target directory. The tests launch the server and exchange LSP
messages over stdin and stdout.

## Scope

The server reads full, versioned buffers from the client. It never opens
the document URI or runs the program. Positions use UTF-16 code units.

While you edit, the lexer supplies tokens and the parser reports syntax
errors. A successful parse adds document symbols, semantic roles, hover
and same-file definitions for functions, types, cases, parameters and
locals. The shared lexer treats `//` as a single operator. The server performs no
arithmetic or type checking.

When both sibling files are open, hover and definition follow the imported
name to its declaration in the current buffer version. For an unopened
module the import is the local binding. The server never scans the disk.
The compiler remains the authority on program validity. Completion,
formatting and rename are still planned.

# zop-lsp

Start `zop-lsp` over stdio for files matching `*.zop` with language ID
`zop`. The [VS Code](../vscode) extension bundles the executable and the
[Neovim](../neovim) plugin finds it on `PATH`.

The [server](../../bootstrap/lsp.zop) ships with the
[Apple Silicon toolchain](../../README.md#run-the-self-hosted-compiler).
Start `.zop/zop lsp` or `.zop/zop-lsp` from the repository root.
`tools/conformance/native.sh` exercises a [Zop protocol
transcript](../../tests/protocol.zop). The independent wire client runs
under `tools/conformance/oracles.sh`.

## Scope

The server reads full, versioned buffers from the client. It never opens
the document URI or runs the program. Positions use UTF-16 code units.

The shared lexer and document index report lexical and structural errors.
The index supplies document symbols, semantic roles, hover
and same-file definitions for functions, types, cases, parameters and
locals. The shared lexer treats `//` as a single operator. The server performs no
arithmetic or type checking.

When both sibling files are open, hover and definition follow the imported
name to its declaration in the current buffer version. For an unopened
module the import is the local binding. The server never scans the disk.
The compiler remains the authority on program validity. Completion,
formatting and rename are still planned.

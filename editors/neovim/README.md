# Zop for Neovim

Open a `.zop` file in Neovim 0.11 or later. The plugin starts Tree-sitter
highlighting and attaches [zop-lsp](../lsp) over stdio. Use `K` for hover and
`:lua vim.lsp.buf.definition()` to follow a name in the current file.

## Build and try it

Run these commands from the repository root with Node.js, Tree-sitter CLI
(tested with 0.27.3), a C compiler and Rust installed.

```sh
cargo build --locked --release --manifest-path editors/lsp/Cargo.toml
export PATH="$PWD/editors/lsp/target/release:$PATH"
editors/neovim/build.sh
nvim --clean --cmd 'set runtimepath^=editors/neovim/dist/zop' examples/answer.zop
```

The build generates a native parser for the current machine. To install,
place the entire built `zop` directory in `pack/local/start/` under Neovim's
data directory. Find that directory with `:echo stdpath('data')`. Keep
`zop-lsp` on Neovim's `PATH`.

## Check the integration

With the same environment, run the headless test from the repository root.

```sh
nvim --clean --headless --cmd 'set runtimepath^=editors/neovim/dist/zop' \
  -c 'luafile editors/neovim/test.lua'
```

The test parses the bootstrap programs, examples and JavaScript benchmark,
follows the light call in `answer.zop` to its definition, then checks
highlighting during in-memory edits. It leaves the files unchanged.

# Zop for VS Code

Install the VSIX matching your extension host with **Extensions: Install from VSIX…**
and open a `.zop` file. The extension includes `zop-lsp`. Go to Definition on
`add` in the last line below jumps to its declaration.

```zop
fn add left: i64, right: i64 -> i64
    left + right

fn answer -> i64
    add 20, 22
```

Syntax highlighting works while you type, including in incomplete files and
fenced Zop examples in `##` documentation. Use `fn`, `main`, `type`, `cases`,
`if`, `loop`, `while` or `doc` in the snippet picker. Zop defaults to four spaces.

To use a separate language server, set `zop.server.path` in **User Settings**
to its absolute path and reload the window. The extension ignores paths in
workspace settings. Clear the setting to use the bundled server again.

## Development

Run these commands from `editors/vscode` with Node.js 22 or newer and the
[native Zop toolchain](../../README.md#run-the-self-hosted-compiler).

```sh
npm ci
npm test
npm run package
```

Packaging bundles `../../.zop/zop-lsp`. Set `ZOP_LSP` to select a different
host binary. Set `VSIX_OUT` to choose
the output filename.

To test the extension in an isolated desktop profile, run `npm run build`
and then `VSCODE_EXECUTABLE=/path/to/Code npm run test:editor`. Use the
desktop executable inside the application bundle, not the shell launcher.

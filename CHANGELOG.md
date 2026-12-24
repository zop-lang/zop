# Changelog

All notable user-visible changes to Zop are recorded here. Zop follows
[Semantic Versioning](https://semver.org/spec/v2.0.0.html) once a surface is
declared stable; before 1.0, each release documents its compatibility boundary.

## Unreleased

- Write counted loops as `loop 0..n` or `loop i = start..stop step delta`.
  Signed steps support reverse traversal. Use `break` and `continue` in
  counted loops and `while`. Go to Definition follows the index.

- Rebuild the Apple Silicon toolchain in Zop, including JavaScript emission
  and the language server. Use `zop` for native builds and `zop test` to
  require agreement with the interpreter and a successful exit.
- Pass named arguments in source order, export scalar objects for C callers
  and evaluate checked layouts with `core.layout`. The former Rust compiler,
  JIT and MLIR adapter remain available through pinned source recovery.

- Use the first bundled Zop modules for integer bounds, byte strings,
  lists and explicit file reads. Navigate between open sibling modules.

- Import sibling modules transitively and share records, distinct words
  and case types without merging unrelated scopes.

- Report matching arithmetic failures and operator offsets in the Zop
  interpreter, Apple Silicon and MLIR executables. Shadow mode checks
  failure diagnostics as well as successful output.

- Select functions from sibling modules with `from greetings import greet`.
  Pass `Io` from the entry point to check standard stream access.
- Only a final conditional can supply a function's implicit return value.

- Trap on native Rust `i64` overflow even when the result is discarded.
  Use `//` to divide integer values.

- Align native Rust `i64` quotient and modulo with Zop floor arithmetic.
  The editor and compiler now share one `//` token.

- Rebuild the Apple Silicon compiler, runtime and driver with
  `zop-arm64 bootstrap ./bootstrap -o <directory>`.

- Highlight Zop in VS Code, Neovim and web examples. Use `zop-lsp` for syntax
  diagnostics, hover, document symbols and same-file definitions.

- Build the ARM64 runtime from Zop in every native bootstrap generation.

- Rebuild the experimental Apple Silicon toolchain with a Zop ARM64 emitter.
  The interpreter now handles records, case tags and distinct words.

- Build the experimental compiler in Zop through MLIR and Cranelift. Verify
  matching MLIR, native objects and executables before installation.
- Load only the arithmetic and function dialects for scalar MLIR modules.

- Set the unreleased bootstrap package version to `0.0.1` and license
  project-owned work under Apache-2.0.
- Bootstrap the Rust stage-0 frontend, typed HIR, MLIR verification, Cranelift
  execution and object emission, and deterministic ECMAScript subset.
- Make MLIR a first-class compiler layer with verifier-gated canonicalization
  and common-subexpression elimination before backend translation.
- Reject malformed function and parameter tables through one typed HIR
  verifier before MLIR or JavaScript lowering.
- Reserve `0.0.x` for internal checkpoints and require an installable, usable
  scalar language before the first public `0.1.0` binary release.
- Add executable affine and composed Layout evaluation and slicing semantics.
- Establish the canonical language, tensor-layout, target, tooling,
  self-hosting, and release contracts.
- Preserve source-order named calls through HIR and native and JavaScript
  lowering, including calling-convention parameter placement.
- Reject ambiguous same-line expressions, delimiter-hidden indentation tabs,
  nonnumeric ordering, and nested returns unsupported by bootstrap HIR; retain
  unit-valued native bindings and source-backed call diagnostics.

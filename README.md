# Zop

**The last language you'll ever need. Strong systems language first.
Tensor-native by design.**

Zop takes its name from `Z`, the alphabet's final letter. People who write Zop
are Zoppers.

Zop is an experimental systems language. Tensor operations should feel
native enough that machine-learning frameworks grow directly from ordinary
Zop code, but machine learning is not its only job. Performance is a
premium. JAX-like purity is too, but we are not functional evangelists.

The compiler should run as fast as it can. Source should read like executable
pseudocode so systems programs and research ideas are easy to whiteboard and
quick to learn.

## Design goals

- Strong systems semantics and native performance.
- Tensor operations that are natural enough to build frameworks from.
- Inspectable CuTe-native Engine and Layout values on every tensor and view.
- Numeric types, rounding, and precision that never change silently by target.
- Purity where it enables optimization, without banning mutation.
- Explicit `Mem` and `Io` capabilities without hidden global state.
- Structured concurrency with lightweight tasks, channels, and data-race checks.
- Fast compilation for scripts, research, and production builds.
- Native monorepo workspaces with target-scale incremental and remote builds.
- First-class Bessemer builds from ordinary Zop manifests and lockfiles.
- An optimized JavaScript browser target with WebAssembly and WebGPU compute
  islands.
- Executable-pseudocode syntax with succinct Python- and English-like phrasing.
- Structured, checked documentation and compiler-backed editor tooling.
- Explicit central processing unit (CPU) and graphics processing unit (GPU)
  targets built on Multi-Level Intermediate Representation (MLIR).

## Run the self-hosted compiler

On Apple Silicon, Zop rebuilds six tools from three installed binaries. The
[compiler](bootstrap/compiler.zop), [driver](bootstrap/driver.zop),
[ARM64 emitter](bootstrap/arm64.zop), [interpreter](bootstrap/interpreter.zop),
[JavaScript emitter](bootstrap/javascript.zop) and [language server](bootstrap/lsp.zop)
are written in Zop. The macOS command line tools assemble and link native code.

With an existing toolchain, run these commands from the checkout. Start with
[recovery](#build-without-an-installed-zop) if you have no Zop binaries.

```sh
/path/to/zop bootstrap ./bootstrap -o .zop
.zop/zop run examples/fibonacci.zop
.zop/zop shadow examples/records.zop
.zop/zop check examples/answer.zop
.zop/zop object examples/answer.zop answer.o
.zop/zop javascript benchmarks/javascript/affine.zop affine.mjs
.zop/zop build examples/hello.zop -o hello
./hello
```

Rebuild after an edit with `.zop/zop bootstrap ./bootstrap -o .zop`.
The installer compares consecutive generations byte for byte. The
[integration tests](docs/architecture/testing.md) check behavior independently.

```sh
.zop/zop test tests/layout.zop
tools/conformance/native.sh
tools/conformance/check-web.sh
```

## Count in either direction

```zop
fn main io: Io -> i64
    loop i = 9..0 step -2
        write io, number(i)

    0
```

This prints `97531`. The stop is exclusive. With no step, the index advances
by one. Use `loop 0..3` to repeat a block three times without naming an index.
Try [loops.zop](examples/loops.zop) for `break` and `continue`.

## Pass I/O to a helper

[This example](examples/imports/main.zop) selects one function from
[greetings.zop](examples/imports/greetings.zop). The `Io` parameter makes
access to standard streams explicit.

```zop
from greetings import greet

fn main io: Io -> i64
    greet io, "Zop"

    0
```

Run `.zop/zop shadow examples/imports/main.zop`. Both paths print
`hello, Zop!`. See [named sibling imports](docs/architecture/self-hosting.md#named-sibling-imports)
for the current limits.

Try [shared types](examples/geometry/main.zop) and the [bundled library](docs/architecture/stdlib.md#experimental-library)
with the native driver.

```sh
.zop/zop shadow examples/geometry/main.zop
.zop/zop shadow examples/library.zop
```

## Edit Zop

Open a `.zop` file in [VS Code](editors/vscode) or [Neovim](editors/neovim).
Both use [zop-lsp](editors/lsp) for syntax errors, semantic highlighting,
hover, an outline and go-to-definition across open sibling files. Other editors can
use the [Tree-sitter grammar](editors/tree-sitter-zop) or start the server
over stdio. The [web preview](editors/web) uses Geist Mono Highlight for
editable examples.

## Architecture

The [native backend](docs/architecture/self-hosting.md) and interpreter
consume the same typed Zop instructions. The JavaScript emitter shares the
lexer and checks its own scalar subset. The pinned [MLIR and Cranelift
backend](docs/architecture/backend.md) provides an independent comparison.
The [roadmap](docs/architecture/roadmap.md) still requires portability,
failure parity and the production self-hosting proof. This is a development
checkpoint at `0.0.1`.

## Build without an installed Zop

A cold build needs the Git history, Rust 1.95, LLVM 22 with MLIR, zstd and the
macOS command line tools. [Recovery](tools/recover.sh) extracts the exact
[previous compiler](https://github.com/zop-lang/zop/tree/be39ac40dfe9a29ce68bfb95e5f42b659e9f1514)
into a new `target/reference` directory. Keep it for differential tests.

```sh
brew install llvm@22 zstd
rustup toolchain install 1.95.0 --profile minimal
export RUSTUP_TOOLCHAIN=1.95.0
prefix="$(brew --prefix llvm@22)"
export LLVM_CONFIG_PATH="$prefix/bin/llvm-config"
export MLIR_SYS_220_PREFIX="$prefix" TABLEGEN_220_PREFIX="$prefix"
export LIBRARY_PATH="$(brew --prefix zstd)/lib"
tools/recover.sh
tools/conformance/oracles.sh
```

If you have the previous Apple Silicon toolchain with `zopc` and `zop-as`,
run `tools/bootstrap.sh .zop --from /path/to/previous` instead. The two-tool
build and subsequent native rebuilds need no Rust or LLVM development libraries.

## Contributing

Open an issue before implementing a new language or compiler contract.

Keep Zop examples executable. Separate logical groups inside a function with a blank line.
Independent Rust oracles follow the [Rust style guide](docs/style/rust.md).

## History

The original [`whitepaper.txt`](docs/history/whitepaper.txt) is preserved
verbatim as the source of the language's first ideas.

The [design lineage](docs/architecture/design-lineage.md) credits the language
and compiler projects that inform the current architecture.

## License

Zop is licensed under the terms of the
[Apache License, Version 2.0](LICENSE). The compiler license does not claim
ownership of programs written in Zop. Future runtime and standard-library code
embedded into user artifacts will receive an explicit output-license contract
before it ships.

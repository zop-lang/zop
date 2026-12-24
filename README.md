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

The [experimental compiler](bootstrap/compiler.zop) reads a Zop entry file
and its named sibling imports, then emits MLIR. Cranelift generates the native object and Clang links it.
The first build uses Rust 1.95 and LLVM/MLIR 22 as described below.

```sh
tools/bootstrap.sh
.zop/zop run examples/fibonacci.zop
.zop/zop emit-hir examples/fibonacci.zop
.zop/zop interpret examples/fibonacci.zop
.zop/zop shadow examples/fibonacci.zop
.zop/zop emit-mlir examples/fibonacci.zop
.zop/zop build examples/fibonacci.zop -o fib
./fib
```

See [shadow testing](docs/architecture/testing.md#semantic-oracle) for the
supported programs and comparison limits. After editing the compiler, rebuild with the installed compiler and Clang.
This command needs no Rust toolchain.

```sh
tools/bootstrap.sh .zop --from .zop
```

The build checks that stages 2 and 3 produce identical MLIR, object files and
executables before installing the compiler. The [bootstrap guide](docs/architecture/self-hosting.md)
describes the supported subset and the remaining production gates.

On Apple Silicon, the [experimental ARM64 backend](docs/architecture/self-hosting.md#self-hosted-arm64-backend)
can rebuild its frontend, interpreter, emitter, runtime and command-line
driver from Zop source. Seed once from the installed MLIR toolchain, then
use the native driver for subsequent builds.

```sh
tools/bootstrap-arm64.sh .zop/arm64 --seed .zop
.zop/arm64/zop-arm64 bootstrap ./bootstrap -o .zop/next
.zop/next/zop-arm64 shadow examples/records.zop
```

The first `bootstrap` is the command. The second is the directory containing
the compiler sources. The native build uses the macOS assembler and linker
and needs no Rust, LLVM development libraries or shell scripts.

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
with either self-hosted driver.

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

The target compiler uses MLIR for tensor optimization and Cranelift for native
CPU code generation. See the
[architecture documentation](docs/architecture/README.md) for the compiler
boundaries and current implementation scope. The
[roadmap](docs/architecture/roadmap.md) defines the earned gates for
self-hosting and 1.0. The [release contract](docs/architecture/releases.md)
binds those gates to GitHub milestones and cargo-dist publication.

## Compiler bootstrap

The unreleased bootstrap package is version `0.0.1`. The
[0.1.0 roadmap milestone](docs/architecture/roadmap.md#010-usable-scalar-language)
is the first public binary release. `0.0.x` artifacts are internal compiler
checkpoints, not supported language releases or versions implied by merging
code.

The current Rust bootstrap implements indentation-aware lexing, parsing,
scalar name and type checking, structurally verified typed high-level
intermediate representation, flat affine and composed Layout evaluation and
slicing, deterministic ECMAScript modules, a verifier-gated MLIR scalar pass
pipeline, and Cranelift just-in-time and object code generation. The JavaScript
slice accepts exact `i32`, `f64`, `bool`, string, and unit representations. The
native executable slice accepts only host `fn` code over `i64` while the
contracts for tensors, ownership, effects, errors, and GPU kernels mature.

Building the Rust seed requires Rust 1.95 and LLVM/MLIR 22.

```sh
# macOS with the llvm@22 Homebrew formula
prefix="$(brew --prefix llvm@22)"
export LLVM_CONFIG_PATH="$prefix/bin/llvm-config"
export MLIR_SYS_220_PREFIX="$prefix" TABLEGEN_220_PREFIX="$prefix"

cargo test --locked --all-targets
cargo run -- javascript benchmarks/javascript/affine.zop affine.mjs
cargo run -- mlir examples/answer.zop
cargo run -- object examples/answer.zop answer.o
```

## Contributing

Open an issue before implementing a new language or compiler contract.

Rust changes follow the [project Rust style guide](docs/style/rust.md).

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

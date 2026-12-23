# Self-hosting

## Experimental compiler

[compiler.zop](../../bootstrap/compiler.zop) compiles its own source.
It tokenizes input, checks names and types, and emits a textual MLIR module.
[zop-codegen](../../src/bin/zop-codegen.rs) parses and verifies that module
with MLIR, then uses Cranelift to emit a native object. The
[driver](../../bootstrap/zop) links the object with the
[bootstrap runtime](../../bootstrap/zop.h) through Clang.

The initial build runs `zop seed`. The Rust parser reads the embedded
compiler source and emits C for this one trusted program. Clang builds
stage 1. Every stage from there emits MLIR. The Rust seed does not run
when the installed compiler builds a user program.

[tools/bootstrap.sh](../../tools/bootstrap.sh) compiles the same Zop file
with stage 1 to produce stage 2, then with stage 2 to produce stage 3.
It compares the MLIR, object files, executables and a further translation
by stage 3 before installation. These comparisons prove that rebuilding
stops changing the compiler on this host. They cannot detect a mistake
shared by every stage.

```sh
tools/bootstrap.sh
.zop/zop run examples/fibonacci.zop
.zop/zop emit-mlir examples/fibonacci.zop
cargo test --locked --test bootstrap_tests
```

After editing the Zop source, run `tools/bootstrap.sh .zop --from .zop`.
This uses the installed frontend and code generator plus the system
C compiler and linker. It needs no Rust toolchain. Run the initial build
again to pick up Rust changes. Add a language feature before using it in
the compiler. Keep the seed building the checked-in source until a
replacement bootstrap root is pinned.

### Typed operations

The frontend resolves scalar operators into [typed HIR](ir.md#scalar-hir-in-zop).
The installer uses the rebuilt compiler to build the reference interpreter
as an ordinary Zop program. The previous bootstrap predates nominal types.
Build this version once with the Rust seed before using it to rebuild itself.

### Self-hosted ARM64 backend

On Apple Silicon, the [Zop emitter](../../bootstrap/arm64.zop) lowers
checked HIR directly to Darwin assembly. Seed it once from the installed
MLIR compiler. The second command runs the native result against the
reference interpreter.

```sh
tools/bootstrap-arm64.sh .zop/arm64 --seed .zop
.zop/arm64/zop-arm64 shadow examples/fibonacci.zop
.zop/arm64/zop-arm64 emit-asm examples/records.zop
tools/bootstrap-arm64.sh .zop/arm64 --from .zop/arm64
```

The last command needs two prior executables, `zopc` and `zop-as`, plus
shell tools and the system assembler and linker. Each generation first
compiles [runtime.zop](../../bootstrap/runtime.zop), then links the new
frontend, emitter and interpreter with that runtime. Both generations
must agree on HIR, assembly and objects for all four inputs and on the
three final executables. No existing `runtime.o` is copied into the build.

Use `--seed` once when upgrading from a compiler that predates the
runtime translation mode. Keep that initial MLIR seed available for
recovery.

The runtime owns process-lifetime allocation, record initialization,
cells, scoped maps, byte strings, integer formatting, buffered output
and process entry. Its private `--runtime` mode exposes word and byte
operations, process state and a fixed set of Darwin library calls to
this trusted source. Ordinary programs cannot resolve those operations.
This is a bootstrap boundary. General foreign calls, typed pointers
and verified unsafe blocks remain language work.

The emitter and interpreter both read the checked instruction stream
with [tape.zop](../../bootstrap/tape.zop). The bootstrap scripts prepend
that file to each tool until Zop has modules. The native driver assembles
each translation with Clang and links it against `runtime.o`. A missing
emitter or unsupported input fails the build. The default `zop` driver
continues to use MLIR and Cranelift.

This initial emitter passes up to eight word-sized arguments in registers
and stores values across calls in distinct stack slots. It rejects
functions that need more than 4,096 slots. Its simple frame layout favors
auditing over compact code. The [parity criteria](testing.md#criteria-for-replacing-a-backend)
still apply before changing the default.

### MLIR boundary

The frontend uses `func` for signatures and calls, `arith` for scalar
operations, and `cf` for branches and assertions. Each mutable local has
a rank-zero `memref<i64>` slot. The translator maps slots to Cranelift
variables and seals blocks after translating all back edges. Cranelift
then resolves the values that reach each join.

All calls use one 64-bit word per argument and zero or one result.
Predicates widen from `i1` to a word before crossing a call boundary.
Strings, mutable cells and scoped maps use process-lifetime handles.
The LLVM dialect describes constant byte strings and their addresses.
Cranelift places those bytes in the object and resolves the addresses.

The internal `zop.checked` attribute selects trapping addition,
subtraction and multiplication. Keep it intact when passing the emitted
module to `zop-codegen`. Generic optimization passes can lose this
information. The code generator accepts the bootstrap emitter's subset,
with no promise of support for arbitrary third-party MLIR.

### Current subset

A program has one `fn main -> i64`. Its result is the exit status from 0
through 255. Use `write` and `number` for output. Input and output are
buffered, and allocated storage lasts for the process. The compiler
supports typed parameters and results, inferred locals, assignment,
forward calls, recursion, `if`/`else`, `while`, short-circuit booleans,
explicit returns and final value expressions. Use spaces for indentation
and one statement per line.

`i64` arithmetic includes `+`, `-`, `*`, `//` and `%`. The last two
operators round the quotient down and give a nonzero remainder the
divisor's sign. Overflow and invalid division trap at runtime. Compile-time
trap diagnostics remain open. The Rust native backend still has the
[numeric limitations](numerics.md) of its own bootstrap.

The native frontend supports immutable records with positional construction,
field selection, enumerations with payload-free cases and distinct i64
wrappers with explicit construction and a value field. Declare types before
their uses. See [records.zop](../../examples/records.zop).

The bootstrap types `str`, `Cell` and `Map` and the functions listed in
`builtins` are a temporary runtime interface. The compiler accepts ASCII
identifiers and byte strings, limits expression nesting to 128 levels and
indentation to 256 spaces. It does not implement the full type system,
modules or ownership. The default code generator remains a Rust binary.

## Production self-hosting

The release roadmap keeps its production checks. The 0.7.0 audit covers
stability, the 0.8.0 proof covers the full compiler and standard library,
and the 0.9.0 cutover requires parity on all supported hosts.

## Entry gate

Every gate must pass before the production bootstrap proof begins.

**Language.** The core specification has no open decisions about syntax,
types, numeric semantics, compile-time evaluation, memory, errors, modules,
packages, standard-library boundaries, functions, or concurrency.

**Stability.** Source semantics, typed HIR, the runtime ABI, and backend
contracts survive three consecutive releases without a breaking redesign.

**Correctness.** Parser, type checker, lowering, interpreter, JIT, and AOT tests
cover the supported language. Fuzzing cannot crash the compiler on user input.

**Dogfooding.** Zop ships a formatter, language server, documentation generator,
build or package tool, substantial systems program, and tensor library or
framework. All remain in use across two releases. The compiler workspace also
builds through the [native Bessemer integration](bsmr.md) from the same
manifests and lockfile.

**Toolchain.** The [standard library](stdlib.md),
[package manager](package-management.md), [workspace system](workspaces.md),
native [Bessemer integration](bsmr.md), modules, diagnostics, foreign calls,
the [artifact store and cache](artifacts.md), and deterministic builds are
production-ready.

**Operations.** Stage 0 builds from pinned sources on every supported host. It
remains auditable without network access.

**Performance.** Compiling the compiler fits published time and memory budgets
on a supported development machine.

Any failed gate blocks production cutover.

## Bootstrap proof

The mature Rust compiler becomes the permanent stage-0 bootstrap root.

Stage 0 stays intentionally small. It uses pinned community crates for token
recognition, MLIR construction, and native code generation where they remove
substantial code. Zop-specific semantics remain in concrete modules, typed IR,
verifiers, and conformance tests so they can be ported without translating a
Rust framework architecture.

```mermaid
flowchart LR
    stage0["Stage 0: Rust compiler"]
    stage1["Stage 1: Zop compiler"]
    stage2["Stage 2: Zop compiler"]
    stage0 -->|"compiles Zop compiler source"| stage1
    stage1 -->|"compiles the same source"| stage2
    stage1 -. "compare IR, behavior, and artifacts" .-> stage2
```

Stage 1 must compile the complete compiler and standard library. Stage 2 must
then compile the same sources without help from stage 0.

Multi-Level Intermediate Representation (MLIR) and Cranelift intermediate
representation (CLIF) dumps make the compiler's decisions comparable.
JIT and AOT tests prove both execution modes.

The two stages must:

- Accept and reject the same conformance corpus.
- Produce identical declaration indexes, resolved public signatures,
  polymorphic HIR, and elaboration instance keys.
- Produce identical normalized HIR, MLIR, and CLIF for that corpus.
- Match the reference interpreter in JIT and AOT modes.
- Pass the same diagnostic, runtime, and ABI tests.
- Produce reproducible compiler artifacts after normalizing paths and
  timestamps.

Any unexplained difference is a failed bootstrap.

## Cutover

Self-hosted components develop as ordinary Zop libraries while stage 0
remains the release compiler. Each component must pass the existing contract
tests before integration. The default compiler changes only after the full
bootstrap proof passes on every supported host.

Stage 0 remains supported after cutover. It is the recovery path when a new
compiler cannot build itself and the audit path for reproducing the toolchain
from non-Zop sources.

MLIR and Cranelift remain external compiler libraries. Self-hosting requires
Zop to implement its own frontend, semantic analysis, lowering, and driver.
It does not require reimplementing either code-generation project.

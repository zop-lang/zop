# Self-hosting

## Experimental compiler

[Prior work: #35](https://github.com/zop-lang/zop/pull/35) established
shared type identities and arithmetic diagnostics. The current development
build adds native objects, an ECMAScript emitter and a language server to
the Apple Silicon toolchain. Production gates below remain open.

### Typed operations

The [frontend](../../bootstrap/compiler.zop) resolves operations into
[typed HIR](ir.md#scalar-hir-in-zop). It evaluates arguments in source order
and passes the resulting registers in parameter order. The interpreter and
ARM64 emitter read the same instruction stream. Both preserve floor division,
floor modulo and the source position of a trap.

### Self-hosted ARM64 backend

Run this only on trusted compiler sources. Rebuilding executes the new tools.

```sh
.zop/zop bootstrap ./bootstrap -o next
next/zop shadow examples/fibonacci.zop
next/zop emit-asm examples/records.zop
```

The [driver](../../bootstrap/driver.zop) locates `zopc` and `zop-as` beside
itself, even through a symlink. Those three binaries, macOS system libraries
and `/usr/bin/clang` suffice. A missing tool fails the command.

The [bootstrap](../../bootstrap/bootstrap.zop) snapshots the tool sources,
builds a runtime and frontend, then asks the new frontend for its library
list. It snapshots those modules before building the emitter. Two complete
generations must produce identical HIR, assembly and objects for eight
translation units and identical executables for all six tools. The service
runtime is linked into the language server. The program runtime and
[bundled modules](stdlib.md#experimental-library) travel beside the tools.
Installation renames individual files after comparison. Use a new directory
when other processes still need the previous installation.

The [runtime](../../bootstrap/runtime.zop) owns records, cells, scoped maps,
byte strings, formatting and buffered I/O. Raw addresses and Darwin process
calls are private to trusted translation modes. The language server uses a
[separate entry point](../../bootstrap/service.zop) that copies live string
bindings and releases the previous request arena after each read.

The [emitter](../../bootstrap/arm64.zop) passes up to eight word-sized
arguments in registers and uses at most 4,096 stack slots. `zop object`
exports freestanding functions with `i64` parameters and results under their
source names. Calls must resolve inside the object. Arithmetic failures trap
in hardware because the caller supplies no Zop runtime.

### Recovery and comparison

[Recovery](../../tools/recover.sh) uses a [pinned Git commit](../../tools/seed-commit)
containing the Rust frontend, C seed, MLIR verifier, Cranelift JIT and original
test suite. It rebuilds that toolchain and passes just its frontend and
assembly emitter to [the two-tool bridge](../../tools/bootstrap.sh). See the
[cold build instructions](../../README.md#build-without-an-installed-zop).

`zop emit-mlir` emits textual MLIR. `zop run-mlir` requires an explicit
`zop-codegen` executable next to the driver. The [comparison
suite](../../tools/conformance/oracles.sh) stages the pinned adapter in a
private directory. The native install never searches for a Rust toolchain.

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
subtraction and multiplication. The `zop.offset` attribute on checked
operations and assertions records the source byte. A `zop.zero` assertion
guards the divisor. Keep these attributes intact when passing the emitted
module to `zop-codegen`. Rebuild the MLIR seed once when upgrading the
code generator and runtime together. Generic optimization passes can lose this
information. The code generator accepts the bootstrap emitter's subset,
with no promise of support for arbitrary third-party MLIR.

### Current subset

A program has one `fn main -> i64` or `fn main io: Io -> i64`. Its result
is the exit status from 0 through 255. The second form checks [explicit
stream access](io.md#experimental-standard-streams) across all modules.
Use `write` and `number` for output. Input and output are
buffered, and allocated storage lasts for the process. The compiler
supports typed parameters and results, inferred locals, assignment,
forward calls, recursion, `if`/`else`, `while`, short-circuit booleans,
explicit returns and final value expressions. Use spaces for indentation
and one statement per line.

[Counted loops](language.md#counted-loops) use `loop 0..limit` or
`loop i = start..stop step delta`. The frontend lowers them to ordinary
branches, comparisons and checked integer operations. The interpreter
and native tools share the zero-step check. Freestanding objects trap
in hardware. General iterators, `zip` and JavaScript loop lowering remain open.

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
packages or ownership.

### Named sibling imports

Place `from greetings import greet` at the top of a file to bind a
declaration from `greetings.zop` in the same directory. Select multiple
names on one line. Dependencies may import their own siblings. Imports
are local to the file, and selecting a name never re-exports it.

The compiler indexes declarations in dependency order before checking
bodies. Each defining module owns its record, case and distinct type
identities. Two imports of the same declaration share an identity.
Identically spelled declarations from separate files remain distinct.
The [geometry example](../../examples/geometry/main.zop) passes a point
across two modules. Cycles, repeated imports from one module, wildcard
imports and symlinked dependencies fail. The bootstrap limits a graph
to 256 files including the entry and 64 levels of dependencies.

The driver asks `zopc --imports` for the first files and
`zopc --dependencies` for each additional set. Each file enters the frontend
as a byte count, a newline, its exact source and a newline. The checked
stream and MLIR use the same snapshot. Byte offsets in bundled programs
refer to that buffer.

```sh
.zop/zop shadow examples/imports/main.zop
```

When upgrading a compiler that predates these imports, use the two-tool
recovery command above once. Subsequent native builds use the Zop driver.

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

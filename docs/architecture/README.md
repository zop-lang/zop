# Architecture

Zop compiles typed programs to native code. Multi-Level Intermediate
Representation (MLIR) optimizes tensor programs. Cranelift generates central
processing unit (CPU) machine code for both just-in-time (JIT) execution and
ahead-of-time (AOT) artifacts.

> **Status:** This directory defines the target architecture. The Rust
> bootstrap now reaches verified MLIR, Cranelift JIT execution, and native
> object emission for `i64` scalar host functions. It also emits deterministic
> ECMAScript modules for a restricted scalar subset. Browser objects, tensor
> lowering, ownership, effects, graphics processing
> unit (GPU) code generation and production cutover remain open. A separate
> [experimental compiler](self-hosting.md) self-hosts through MLIR and Cranelift.

## Compilation pipeline

```mermaid
flowchart LR
    source["Zop source"] --> frontend["Frontend"]
    frontend --> hir["Typed HIR"]
    hir --> place["Target placement"]
    place --> mlir["MLIR optimization"]
    place --> browser["Browser IR"]
    mlir --> base["CLIF-ready MLIR"]
    hir --> oracle["Reference interpreter"]
    base --> translator["MLIR -> CLIF"]
    translator --> cranelift["Cranelift"]
    cranelift --> jit["JIT memory"]
    cranelift --> object["AOT object file"]
    browser --> javascript["Optimized ECMAScript"]
```

High-level intermediate representation (HIR) records Zop semantics after
name and type checking. Target placement preserves browser structure in browser
IR or sends tensor and native computation to MLIR. MLIR rewrites tensor
operations into explicit control flow and memory access. The experimental
[scalar interpreter](testing.md#semantic-oracle) evaluates checked operations
before those transformations. The native
backend translates the same form to Cranelift intermediate representation
(CLIF).

## Boundaries

| Area | Owns | Does not own |
| --- | --- | --- |
| [Language](language.md) | Source-level behavior and open language decisions | Compiler representation |
| [Numeric semantics](numerics.md) | Types, division, rounding, casts, nonfinite values, traps, and cross-target fidelity | Tensor shape rules |
| [Tensor layouts](layouts.md) | CuTe Engine and Layout, axes, modes, broadcasting, views, ABI, tooling, and lowering | Tensor algorithms |
| [Layout expressions](layout-expressions.md) | Affine and composed maps, internal offsets, analysis, atoms, and conformance | Tensor algorithms |
| [Indexing and slicing](indexing.md) | Tensor queries, negative indices, slices, residual layouts, bounds, ownership, and lowering | Advanced tensor algorithms |
| [SIMD and vectorization](simd.md) | Semantic vector operations, legality, schedules, MLIR Vector, CLIF, reports, and proof gates | Concurrency and GPU scheduling |
| [Generics](generics.md) | Type parameters, constraints, inference, specialization, and coherence | Implementation schedule |
| [Compile-time values](compile-time.md) | Pure evaluation, `known`, and specialization | Runtime configuration |
| [Standard library](stdlib.md) | Core types, algorithms, capabilities, and official-package boundary | Application frameworks |
| [Packages and builds](package-management.md) | Package layout, imports, dependency resolution, hermetic builds, and publishing | Workspace topology |
| [Workspaces and monorepos](workspaces.md) | Members, target addresses, graph selection, and shared policy | Package semantics |
| [Artifacts and caching](artifacts.md) | Content identity, action reuse, project views, exports, and garbage collection | Compilation semantics |
| [Bessemer integration](bsmr.md) | Semantic build-graph protocol, compiler actions, cache identity, and compatibility | Build scheduling and execution |
| [Frontend](frontend.md) | Source text through typed HIR | Optimization and target layout |
| [Memory](memory.md) | Ownership, borrowing, `Mem`, and managed regions | Storage implementation |
| [Input and output](io.md) | Explicit capabilities, buffering, and cancellation | Device services |
| [Concurrency](concurrency.md) | Tasks, channels, structured lifetimes, scheduling, and parallelism | Host-specific I/O |
| [Callables](callables.md) | Members, calls, methods, closures, and dispatch | Function implementation |
| [Errors](errors.md) | Typed failure channels, propagation, recovery, and mandatory handling | Runtime traps and diagnostics presentation |
| [Diagnostics](diagnostics.md) | Compiler codes, spans, rendering, and machine output | Language failures and runtime traps |
| [Documentation](documentation.md) | Structured comments, checked tags and examples, generated reference, and books | Language semantics |
| [Developer tooling](tooling.md) | Formatting, highlighting, compiler queries, LSP, and editor integrations | Editor implementation policy |
| [Intermediate representations](ir.md) | Representation layers, lowering, and verification | Machine-code emission |
| [Backend](backend.md) | CLIF translation and Cranelift code generation | Source semantics |
| [Runtime](runtime.md) | Native application binary interface, memory, host services, traps, and execution domains | Compilation policy |
| [CPU and GPU](gpu.md) | `fn` host code, `kn` kernels, placement, and launches | Vendor implementation details |
| [Web and browser](web.md) | ECMAScript, compute islands, DOM capabilities, bindings, and framework boundary | Browser implementation |
| [Web standards](../standards/web/README.md) | Pinned external requirements, suite revisions, support status, and conformance evidence | Compiler architecture |
| [Performance](performance.md) | Target floors, forbidden overhead, benchmarks, and change gates | Language semantics |
| [Testing](testing.md) | Semantic oracle, conformance, and performance gates | Language design |
| [Roadmap](roadmap.md) | Earned implementation, self-hosting, and 1.0 gates | Calendar commitments |
| [Releases](releases.md) | Milestone gates, cargo-dist publication, artifacts, and attestations | Language capability definitions |
| [Self-hosting](self-hosting.md) | Readiness gates, bootstrap proof, and cutover | Language or backend redesign |
| [Design lineage](design-lineage.md) | Sources, credit, and composition rationale | Compatibility promises |

Each boundary has one producer and one verifier. A stage either produces its
documented output or returns a diagnostic. It never substitutes another
compiler path.

## Initial scope

The first vertical slice targets the native CPU and statically typed `i64` host
functions. It works in both JIT and AOT modes. Fixed-rank tensors follow.
Fixed-width CPU SIMD follows the tensor legality and scalar conformance gates.
Implicit dynamic typing is not part of the language. GPU code generation and
self-hosting remain out of scope until their semantics have explicit contracts.

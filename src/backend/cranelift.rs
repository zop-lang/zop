// Copyright (c) 2024-2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

//! Restricted scalar intermediate representation to Cranelift executable and object code.
//!
//! Just-in-time and object modules share declaration and function construction.
//! Both modes declare every symbol first, define every function second, and
//! reject the artifact before executable memory or object bytes escape.

use std::collections::HashMap;

use cranelift_codegen::{
    Context as CodegenContext,
    ir::{AbiParam, Signature, UserFuncName, types},
    settings::{self, Configurable},
};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{DataDescription, FuncId, Linkage, Module as _, default_libcall_names};
use cranelift_object::{ObjectBuilder, ObjectModule};

use crate::{hir, mlir::with_verified_module};

use super::{
    error::{BackendResult, backend_error},
    ffi, scalar,
    translate::translate,
};

/// Executable module plus the verified signatures allowed through its safe API.
pub struct JitArtifact {
    /// Cranelift owner that keeps finalized executable memory alive.
    module: JITModule,

    /// Exported symbols mapped to their checked invocation contracts.
    functions: HashMap<String, JitFunction>,
}

/// Cranelift symbol and scalar calling convention for one exported function.
struct JitFunction {
    /// Module-local function handle used to obtain finalized code.
    id: FuncId,

    /// Number of `i64` arguments accepted by the bootstrap invocation API.
    parameter_count: usize,

    /// Whether the function produces the required `i64` result.
    returns_value: bool,
}

impl JitArtifact {
    /// Invoke an exported function with the initial scalar calling convention.
    ///
    /// # Errors
    ///
    /// Returns a backend diagnostic when the symbol is unknown or its checked
    /// signature is not an `i64`-returning function of the supplied arity.
    #[expect(
        unsafe_code,
        reason = "the safe wrapper proves the private JIT signature metadata before invocation"
    )]
    pub fn invoke_i64(&self, name: &str, arguments: &[i64]) -> BackendResult<i64> {
        let function = self
            .functions
            .get(name)
            .ok_or_else(|| backend_error("B0005", format!("unknown JIT function `{name}`")))?;
        if arguments.len() != function.parameter_count || !function.returns_value {
            return Err(backend_error(
                "B0006",
                "JIT invocation does not match an i64-returning function signature",
            ));
        }
        let pointer = self.module.get_finalized_function(function.id);
        // SAFETY: `functions` is built from the same verified scalar module as
        // `module`. The checks above prove this symbol returns `i64` and accepts
        // exactly the supplied number of `i64` arguments.
        unsafe { ffi::invoke_i64(pointer, arguments) }
    }
}

/// Compile typed Zop code into executable memory owned by the returned artifact.
///
/// # Errors
///
/// Returns a lowering or backend diagnostic when MLIR translation, target
/// construction, function definition, or finalization fails.
pub fn compile_jit(hir: &hir::Module) -> BackendResult<JitArtifact> {
    with_verified_module(hir, |module| emit_jit(&translate(module)?))
}

/// Compile typed Zop code into a native object for the current host.
///
/// # Errors
///
/// Returns a lowering or backend diagnostic when the host target, translation,
/// function definition, or object emission fails.
pub fn compile_object(hir: &hir::Module) -> BackendResult<Vec<u8>> {
    with_verified_module(hir, |module| emit_object(&translate(module)?))
}

fn emit_jit(input: &scalar::Module) -> BackendResult<JitArtifact> {
    let builder = JITBuilder::new(default_libcall_names())
        .map_err(|error| backend_error("B0003", error.to_string()))?;
    let mut module = JITModule::new(builder);
    let declared = declare_functions(&mut module, input)?;
    define_functions(&mut module, input, &declared)?;
    module.finalize_definitions().map_err(|error| backend_error("B0003", error.to_string()))?;
    let functions = input
        .functions
        .iter()
        .zip(declared)
        .map(|(function, id)| {
            (
                function.name.clone(),
                JitFunction {
                    id,
                    parameter_count: function.parameter_count,
                    returns_value: function.returns_value,
                },
            )
        })
        .collect();
    Ok(JitArtifact { module, functions })
}

pub(super) fn emit_object(input: &scalar::Module<'_, '_>) -> BackendResult<Vec<u8>> {
    // Darwin executables cannot relocate absolute references in the text section.
    let mut flags = settings::builder();
    flags.enable("is_pic").map_err(|error| backend_error("B0004", error.to_string()))?;
    let isa = cranelift_native::builder()
        .map_err(|error| backend_error("B0004", error))?
        .finish(settings::Flags::new(flags))
        .map_err(|error| backend_error("B0004", error.to_string()))?;
    let builder = ObjectBuilder::new(isa, "zop", default_libcall_names())
        .map_err(|error| backend_error("B0004", error.to_string()))?;
    let mut module = ObjectModule::new(builder);
    for (name, bytes) in &input.strings {
        let id = module
            .declare_data(name, Linkage::Local, false, false)
            .map_err(|error| backend_error("B0004", error.to_string()))?;
        let mut data = DataDescription::new();
        data.define(bytes.to_bytes_with_nul().into());
        module.define_data(id, &data).map_err(|error| backend_error("B0004", error.to_string()))?;
    }
    let declared = declare_functions(&mut module, input)?;
    define_functions(&mut module, input, &declared)?;
    module.finish().emit().map_err(|error| backend_error("B0004", error.to_string()))
}

fn declare_functions<M: cranelift_module::Module>(
    module: &mut M,
    input: &scalar::Module,
) -> BackendResult<Vec<FuncId>> {
    input
        .functions
        .iter()
        .map(|function| {
            module
                .declare_function(
                    &function.name,
                    if function.blocks.is_empty() { Linkage::Import } else { Linkage::Export },
                    &signature(module, function.parameter_count, function.returns_value),
                )
                .map_err(|error| backend_error("B0003", error.to_string()))
        })
        .collect()
}

fn define_functions<M: cranelift_module::Module>(
    module: &mut M,
    input: &scalar::Module,
    declared: &[FuncId],
) -> BackendResult<()> {
    for (function, id) in input.functions.iter().zip(declared) {
        if function.blocks.is_empty() {
            continue;
        }
        let mut context = module.make_context();
        context.func.signature =
            signature(module, function.parameter_count, function.returns_value);
        context.func.name = UserFuncName::user(0, id.as_u32());
        build_function(module, &mut context, function)?;
        module
            .define_function(*id, &mut context)
            .map_err(|error| backend_error("B0003", error.to_string()))?;
    }
    Ok(())
}

fn build_function<M: cranelift_module::Module>(
    module: &mut M,
    context: &mut CodegenContext,
    function: &scalar::Function,
) -> BackendResult<()> {
    let mut builder_context = FunctionBuilderContext::new();
    let mut builder = FunctionBuilder::new(&mut context.func, &mut builder_context);
    super::translate::body(module, &mut builder, function)?;
    builder.finalize(module.target_config());
    Ok(())
}

fn signature<M: cranelift_module::Module>(
    module: &M,
    parameter_count: usize,
    returns_value: bool,
) -> Signature {
    let mut signature = module.make_signature();
    signature.params = vec![AbiParam::new(types::I64); parameter_count];
    if returns_value {
        signature.returns.push(AbiParam::new(types::I64));
    }
    signature
}

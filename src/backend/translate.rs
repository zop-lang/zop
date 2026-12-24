// Copyright (c) 2024-2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

//! Lower verified scalar MLIR directly into Cranelift.
//!
//! 1. Collect signatures and immutable data before resolving any calls.
//! 2. Allocate every control-flow block before translating its predecessors.
//! 3. Let Cranelift's variable builder construct SSA for nonescaping scalar
//!    slots. Seal after the last back edge, so loop-carried values are known.

use std::{collections::HashMap, ffi::c_void};

use cranelift_codegen::ir::{self, InstBuilder, TrapCode, condcodes::IntCC, types};
use cranelift_frontend::{FunctionBuilder, Variable};
use cranelift_module::{FuncOrDataId, Module};
use melior::ir::{
    Module as MlirModule, RegionLike, Type, ValueLike,
    attribute::{AttributeLike, IntegerAttribute, TypeAttribute},
    block::BlockLike,
    operation::{OperationLike, OperationRef},
    r#type::{FunctionType, IntegerType, MemRefType, ShapedTypeLike},
};
use melior::{Context, dialect::DialectRegistry, utility::register_all_dialects};

use super::{
    cranelift,
    error::{BackendResult, backend_error, lowering_error},
    ffi, scalar,
};
use crate::diagnostic::Diagnostics;

/// Lower a module from the Zop emitter to a native object on this host.
///
/// # Errors
///
/// Reject malformed modules and operations outside the bootstrap boundary.
pub fn mlir_object(source: &str) -> Result<Vec<u8>, Diagnostics> {
    if source.contains('\0') {
        return Err(lowering_error("M0002", "unexpected NUL in MLIR"));
    }
    let registry = DialectRegistry::new();
    register_all_dialects(&registry);
    let context = Context::new();
    context.append_dialect_registry(&registry);
    let module = MlirModule::parse(&context, source)
        .ok_or_else(|| lowering_error("M0002", "cannot parse bootstrap MLIR"))?;
    if !module.as_operation().verify() {
        return Err(lowering_error("M0002", "invalid bootstrap MLIR"));
    }
    cranelift::emit_object(&translate(&module)?)
}

fn invalid(message: impl ToString) -> Diagnostics {
    backend_error("B0002", message.to_string())
}

fn symbol(op: OperationRef<'_, '_>, attr: &str) -> BackendResult<String> {
    let name = ffi::text(op.attribute(attr).map_err(invalid)?)?;
    if name.contains('\0') {
        return Err(invalid("NUL in symbol name"));
    }
    Ok(name.to_owned())
}

/// Only the scalar word ABI crosses the native call boundary.
pub(super) fn translate<'c, 'm>(
    module: &'m MlirModule<'c>,
) -> BackendResult<scalar::Module<'c, 'm>> {
    let mut functions = Vec::new();
    let mut strings = Vec::new();
    let mut current = module.body().first_operation();
    while let Some(op) = current {
        let ident = op.name();
        let kind = ident.as_string_ref().as_str().map_err(invalid)?;
        let sym = symbol(op, "sym_name")?;
        match kind {
            "func.func" => functions.push(function(op, sym)?),
            "llvm.mlir.global" if op.has_attribute("constant") => {
                let value = ffi::text(op.attribute("value").map_err(invalid)?)?;
                let bytes =
                    std::ffi::CStr::from_bytes_with_nul(value.as_bytes()).map_err(invalid)?;
                strings.push((sym, bytes));
            }
            _ => {
                return Err(backend_error(
                    "B0001",
                    format!("unsupported top-level operation {kind}"),
                ));
            }
        }
        current = op.next_in_block();
    }
    Ok(scalar::Module { functions, strings })
}

fn word(ty: Type<'_>) -> BackendResult<()> {
    let int = IntegerType::try_from(ty).map_err(invalid)?;
    if !int.is_signless() || int.width() != 64 {
        return Err(invalid("expected i64"));
    }
    Ok(())
}

fn function<'c, 'm>(
    op: OperationRef<'c, 'm>,
    name: String,
) -> BackendResult<scalar::Function<'c, 'm>> {
    let ty = TypeAttribute::try_from(op.attribute("function_type").map_err(invalid)?)
        .map_err(invalid)?;
    let ty = FunctionType::try_from(ty.value()).map_err(invalid)?;
    if ty.result_count() > 1 {
        return Err(invalid("multiple function results"));
    }
    for i in 0..ty.input_count() {
        word(ty.input(i).map_err(invalid)?)?;
    }
    if ty.result_count() == 1 {
        word(ty.result(0).map_err(invalid)?)?;
    }
    let mut blocks = Vec::new();
    let mut current = op.region(0).map_err(invalid)?.first_block();
    while let Some(block) = current {
        if !blocks.is_empty() && block.argument_count() != 0 {
            return Err(invalid("only the entry block may have arguments"));
        }
        blocks.push(block);
        current = block.next_in_region();
    }
    Ok(scalar::Function {
        name,
        parameter_count: ty.input_count(),
        returns_value: ty.result_count() == 1,
        blocks,
    })
}

/// MLIR identities are opaque handles. Keys never outlive the current function.
#[derive(Default)]
struct Locals {
    /// Register values, including normalized boolean predicates.
    values: HashMap<*const c_void, ir::Value>,
    /// Only rank-zero, nonescaping i64 allocations can become variables.
    slots: HashMap<*const c_void, Variable>,
    /// Branch targets indexed by the original MLIR block identity.
    blocks: HashMap<*mut c_void, ir::Block>,
}

/// Translate one function after declaring every symbol in the module.
pub(super) fn body<M: Module>(
    module: &mut M,
    builder: &mut FunctionBuilder<'_>,
    function: &scalar::Function<'_, '_>,
) -> BackendResult<()> {
    let mut locals = Locals::default();
    for block in &function.blocks {
        locals.blocks.insert(block.to_raw().ptr, builder.create_block());
    }
    for (index, block) in function.blocks.iter().enumerate() {
        let target = locals.blocks[&block.to_raw().ptr];
        builder.switch_to_block(target);
        if index == 0 {
            builder.append_block_params_for_function_params(target);
            for (i, &param) in builder.block_params(target).iter().enumerate() {
                locals.values.insert(block.argument(i).map_err(invalid)?.to_raw().ptr, param);
            }
        }
        let mut current = block.first_operation();
        while let Some(op) = current {
            locals.emit(module, builder, op)?;
            current = op.next_in_block();
        }
    }
    builder.seal_all_blocks();
    Ok(())
}

impl Locals {
    fn value(&self, op: OperationRef<'_, '_>, i: usize) -> BackendResult<ir::Value> {
        let key = op.operand(i).map_err(invalid)?.to_raw().ptr;
        self.values
            .get(&key)
            .copied()
            .ok_or_else(|| invalid("expected a previously defined scalar"))
    }

    fn slot(&self, op: OperationRef<'_, '_>, i: usize) -> BackendResult<Variable> {
        let key = op.operand(i).map_err(invalid)?.to_raw().ptr;
        self.slots.get(&key).copied().ok_or_else(|| invalid("expected a scalar slot"))
    }

    fn target(&self, op: OperationRef<'_, '_>, i: usize) -> BackendResult<ir::Block> {
        let key = op.successor(i).map_err(invalid)?.to_raw().ptr;
        self.blocks.get(&key).copied().ok_or_else(|| invalid("unknown branch target"))
    }

    fn emit<M: Module>(
        &mut self,
        module: &mut M,
        b: &mut FunctionBuilder<'_>,
        op: OperationRef<'_, '_>,
    ) -> BackendResult<()> {
        let ident = op.name();
        let kind = ident.as_string_ref().as_str().map_err(invalid)?;
        let value = |i| self.value(op, i);
        let result = match kind {
            "arith.constant" => {
                let ty = op.result(0).map_err(invalid)?.r#type();
                let n = integer(op, "value")?;
                if IntegerType::try_from(ty).map_err(invalid)?.width() == 1 {
                    b.ins().iconst(types::I8, n & 1)
                } else {
                    word(ty)?;
                    b.ins().iconst(types::I64, n)
                }
            }
            "arith.mulsi_extended" => {
                word(op.result(0).map_err(invalid)?.r#type())?;
                let (x, y) = (value(0)?, value(1)?);
                let high = b.ins().smulhi(x, y);
                self.values.insert(op.result(1).map_err(invalid)?.to_raw().ptr, high);
                b.ins().imul(x, y)
            }
            "arith.extui" | "arith.extsi" => {
                word(op.result(0).map_err(invalid)?.r#type())?;
                if IntegerType::try_from(op.operand(0).map_err(invalid)?.r#type())
                    .map_err(invalid)?
                    .width()
                    != 1
                {
                    return Err(invalid("expected an i1 predicate"));
                }
                // Cranelift predicates are bytes containing 0 or 1. MLIR
                // sign-extends a true i1 to all ones (e.g. x * 1).
                let bit = b.ins().uextend(types::I64, value(0)?);
                if kind == "arith.extsi" { b.ins().ineg(bit) } else { bit }
            }
            "llvm.ptrtoint" => {
                word(op.result(0).map_err(invalid)?.r#type())?;
                value(0)?
            }
            "llvm.mlir.addressof" => {
                let name = symbol(op, "global_name")?;
                let Some(FuncOrDataId::Data(id)) = module.get_name(&name) else {
                    return Err(invalid("unknown data symbol"));
                };
                let reference = module.declare_data_in_func(id, b.func);
                b.ins().symbol_value(types::I64, reference)
            }
            "memref.alloca" => {
                let result = op.result(0).map_err(invalid)?;
                let ty = MemRefType::try_from(result.r#type()).map_err(invalid)?;
                if ty.rank() != 0 || op.operand_count() != 0 {
                    return Err(invalid("expected a scalar stack slot"));
                }
                word(ty.element())?;
                self.slots.insert(result.to_raw().ptr, b.declare_var(types::I64));
                return Ok(());
            }
            "memref.store" => {
                b.def_var(self.slot(op, 1)?, value(0)?);
                return Ok(());
            }
            "memref.load" => b.use_var(self.slot(op, 0)?),
            "func.call" => {
                let name = symbol(op, "callee")?;
                let Some(FuncOrDataId::Func(id)) = module.get_name(&name) else {
                    return Err(invalid("unknown callee"));
                };
                let reference = module.declare_func_in_func(id, b.func);
                let args = (0..op.operand_count()).map(value).collect::<BackendResult<Vec<_>>>()?;
                let call = b.ins().call(reference, &args);
                if op.result_count() == 0 {
                    return Ok(());
                }
                b.inst_results(call)[0]
            }
            "cf.br" | "cf.cond_br" | "cf.assert" | "func.return" => {
                return self.control(module, b, op, kind);
            }
            _ if kind.starts_with("arith.") && op.operand_count() == 2 => {
                arithmetic(module, b, op, kind, value(0)?, value(1)?)?
            }
            _ => return Err(backend_error("B0001", format!("unsupported MLIR operation {kind}"))),
        };
        self.values.insert(op.result(0).map_err(invalid)?.to_raw().ptr, result);
        Ok(())
    }

    fn control<M: Module>(
        &self,
        module: &mut M,
        b: &mut FunctionBuilder<'_>,
        op: OperationRef<'_, '_>,
        kind: &str,
    ) -> BackendResult<()> {
        match kind {
            "cf.br" => {
                b.ins().jump(self.target(op, 0)?, &[]);
            }
            "cf.cond_br" => {
                b.ins().brif(
                    self.value(op, 0)?,
                    self.target(op, 0)?,
                    &[],
                    self.target(op, 1)?,
                    &[],
                );
            }
            "cf.assert" => {
                let valid = self.value(op, 0)?;
                if op.has_attribute("zop.offset") {
                    let failed = b.ins().icmp_imm_s(IntCC::Equal, valid, 0);
                    arithmetic_trap(module, b, op, failed)?;
                } else {
                    // Freestanding stage-zero JIT and object functions do
                    // not link the process runtime.
                    b.ins().trapz(valid, TrapCode::INTEGER_OVERFLOW);
                }
            }
            "func.return" => {
                let results = (0..op.operand_count())
                    .map(|i| self.value(op, i))
                    .collect::<BackendResult<Vec<_>>>()?;
                b.ins().return_(&results);
            }
            _ => return Err(invalid("unsupported terminator")),
        }
        Ok(())
    }
}

fn integer(op: OperationRef<'_, '_>, key: &str) -> BackendResult<i64> {
    Ok(IntegerAttribute::try_from(op.attribute(key).map_err(invalid)?)
        .map_err(invalid)?
        .signed_value())
}

// Emit a cold edge only for self-hosted programs with the process ABI.
// Materialize the operator's source offset only on the failing edge.
fn arithmetic_trap<M: Module>(
    module: &mut M,
    b: &mut FunctionBuilder<'_>,
    op: OperationRef<'_, '_>,
    failed: ir::Value,
) -> BackendResult<()> {
    let offset = integer(op, "zop.offset")?;
    if offset < 0 {
        return Err(invalid("negative arithmetic source offset"));
    }
    let Some(FuncOrDataId::Func(id)) = module.get_name("z_arithmetic_trap") else {
        return Err(invalid("missing arithmetic trap runtime"));
    };
    let signature = &module.declarations().get_function_decl(id).signature;
    if signature.params.len() != 2 || !signature.returns.is_empty() {
        return Err(invalid("invalid arithmetic trap signature"));
    }

    let trap = b.create_block();
    let next = b.create_block();
    b.set_cold_block(trap);
    b.ins().brif(failed, trap, &[], next, &[]);
    b.switch_to_block(trap);
    let position = b.ins().iconst(types::I64, offset);
    let zero = b.ins().iconst(types::I64, i64::from(op.has_attribute("zop.zero")));
    let handler = module.declare_func_in_func(id, b.func);
    b.ins().call(handler, &[position, zero]);
    b.ins().trap(TrapCode::INTEGER_OVERFLOW);
    b.switch_to_block(next);
    Ok(())
}

fn arithmetic<M: Module>(
    module: &mut M,
    b: &mut FunctionBuilder<'_>,
    op: OperationRef<'_, '_>,
    kind: &str,
    x: ir::Value,
    y: ir::Value,
) -> BackendResult<ir::Value> {
    if let Ok(checked) = op.attribute("zop.checked") {
        if !checked.is_unit() {
            return Err(invalid("zop.checked must be a unit attribute"));
        }
        let (value, overflow) = match kind {
            "arith.addi" => b.ins().sadd_overflow(x, y),
            "arith.subi" => b.ins().ssub_overflow(x, y),
            "arith.muli" => b.ins().smul_overflow(x, y),
            _ => return Err(invalid("unsupported checked operation")),
        };
        arithmetic_trap(module, b, op, overflow)?;
        return Ok(value);
    }
    Ok(match kind {
        "arith.addi" => b.ins().iadd(x, y),
        "arith.subi" => b.ins().isub(x, y),
        "arith.muli" => b.ins().imul(x, y),
        "arith.divsi" => b.ins().sdiv(x, y),
        "arith.remsi" => b.ins().srem(x, y),
        "arith.andi" => b.ins().band(x, y),
        "arith.shrsi" => b.ins().sshr(x, y),
        "arith.ori" => b.ins().bor(x, y),
        "arith.xori" => b.ins().bxor(x, y),
        "arith.cmpi" => b.ins().icmp(predicate(integer(op, "predicate")?)?, x, y),
        "arith.floordivsi" => {
            // Cranelift truncates. Only an inexact quotient with opposite
            // operand signs needs one more step towards negative infinity.
            let q = b.ins().sdiv(x, y);
            let rem = b.ins().srem(x, y);
            let different = b.ins().bxor(x, y);
            let negative = b.ins().icmp_imm_s(IntCC::SignedLessThan, different, 0);
            let inexact = b.ins().icmp_imm_s(IntCC::NotEqual, rem, 0);
            let adjust = b.ins().band(negative, inexact);
            let subtract = b.ins().uextend(types::I64, adjust);
            b.ins().isub(q, subtract)
        }
        _ => return Err(backend_error("B0001", format!("unsupported MLIR operation {kind}"))),
    })
}

fn predicate(code: i64) -> BackendResult<IntCC> {
    Ok(match code {
        0 => IntCC::Equal,
        1 => IntCC::NotEqual,
        2 => IntCC::SignedLessThan,
        3 => IntCC::SignedLessThanOrEqual,
        4 => IntCC::SignedGreaterThan,
        5 => IntCC::SignedGreaterThanOrEqual,
        _ => return Err(invalid("unsupported comparison predicate")),
    })
}

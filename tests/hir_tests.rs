// Copyright (c) 2024-2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

//! Typed high-level intermediate representation invariant tests.

use zop::{
    diagnostic::Stage,
    frontend::analyze,
    hir::{self, FunctionId, LocalId},
};

#[test]
fn invariant_function_identity_matches_module_order() {
    let mut module = analyze("fn answer -> i64\n    42\n").expect("source should type-check");
    module.functions[0].id = FunctionId(1);

    assert_invalid(&module, "H0001", "function identity");
}

#[test]
fn invariant_function_names_are_unique() {
    let source = "fn first -> i64\n    1\nfn second -> i64\n    2\n";
    let mut module = analyze(source).expect("source should type-check");
    module.functions[1].name = module.functions[0].name.clone();

    assert_invalid(&module, "H0001", "function name");
}

#[test]
fn invariant_parameter_identity_matches_signature_order() {
    let mut module =
        analyze("fn identity value: i64 -> i64\n    value\n").expect("source should type-check");
    module.functions[0].parameters[0].id = LocalId(1);

    assert_invalid(&module, "H0002", "parameter identity");
}

#[test]
fn invariant_parameter_names_are_unique() {
    let source = "fn select left: i64, right: i64 -> i64\n    left\n";
    let mut module = analyze(source).expect("source should type-check");
    module.functions[0].parameters[1].name = module.functions[0].parameters[0].name.clone();

    assert_invalid(&module, "H0002", "parameter name");
}

fn assert_invalid(module: &hir::Module, code: &str, message: &str) {
    let errors = hir::verify(module).expect_err("malformed HIR must fail verification");

    assert_eq!(errors[0].stage, Stage::Verify);
    assert_eq!(errors[0].code, code);
    assert!(errors[0].message.contains(message));
}

// Copyright (c) 2024-2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

//! Hegel checks generated scalar expressions against Rust in the just-in-time (JIT)
//! compiler. The fixed corpus also checks C and C++ across the native boundary.
//!
//! 1. Compile the same Zop module with the JIT and ahead of time (AOT).
//! 2. Check the JIT against Rust and stream the inputs and Rust answers to disk.
//! 3. Link the AOT object twice. Each caller checks its own arithmetic and the
//!    Zop result against every Rust answer.

use std::{
    fmt::Write as _,
    fs::{self, File},
    io::{BufWriter, Write as _},
    path::Path,
    process::{self, Command},
};

use hegel::{
    TestCase,
    generators::{self as gs, Generator},
};
use zop::{
    backend::{compile_jit, compile_object},
    frontend::analyze,
};

/// Rust implementation of one operator in the generated expressions.
type Binary = fn(i64, i64) -> i64;

const OPERATORS: [(&str, Binary); 3] =
    [("+", |x, y| x + y), ("-", |x, y| x - y), ("*", |x, y| x * y)];

#[hegel::test]
fn invariant_generated_expressions_match_rust(tc: TestCase) {
    let x = i64::from(tc.draw(gs::integers::<i8>()));
    let y = i64::from(tc.draw(gs::integers::<i8>()));
    let leaf = hegel::one_of!(
        gs::sampled_from(vec![(String::from("x"), x), (String::from("y"), y)]),
        gs::integers::<i8>().map(|n| (n.to_string(), i64::from(n))),
    );
    // Carry the Rust value alongside the source so shrinking preserves the expected result.
    let expressions = gs::recursive(leaf, |sub| {
        hegel::tuples!(sub.clone(), gs::sampled_from(&OPERATORS), sub).map(
            |((left, a), (op, apply), (right, b))| (format!("({left} {op} {right})"), apply(a, b)),
        )
    });
    // Eight signed-byte leaves bound every intermediate magnitude by 128^8.
    let (body, expected) = tc.draw(expressions.max_leaves(8));
    let source = format!("fn evaluate x: i64, y: i64 -> i64\n    {body}\n");
    let hir = analyze(&source).unwrap();
    let jit = compile_jit(&hir).unwrap();
    let actual = jit.invoke_i64("evaluate", &[x, y]).unwrap();
    assert_eq!(actual, expected, "{body} at x={x}, y={y}");
}

/// All four languages evaluate the same mathematical function of two signed integers.
struct Case {
    /// Zop may also express the computation with local bindings or calls.
    body: String,
    /// Expression in the common C and C++ arithmetic subset.
    expression: String,
    /// Rust computes the answer independently of the generated source.
    evaluate: Box<dyn Fn(i64, i64) -> i64>,
}

impl Case {
    fn new(expression: impl Into<String>, evaluate: impl Fn(i64, i64) -> i64 + 'static) -> Self {
        let expression = expression.into();
        Self { body: expression.clone(), expression, evaluate: Box::new(evaluate) }
    }

    fn with_body(mut self, body: &str) -> Self {
        self.body = body.into();
        self
    }
}

#[test]
fn invariant_native_expressions_agree_with_rust_c_and_cpp() {
    // Four factors of magnitude at most 2^15 fit in i64, including every intermediate.
    let values = (i8::MIN..=i8::MAX).map(i64::from).chain([i16::MIN.into(), i16::MAX.into()]);
    let inputs =
        values.clone().flat_map(|x| values.clone().map(move |y| (x, y))).collect::<Vec<_>>();
    let mut cases = vec![
        Case::new("x + y * x", |x, y| x + y * x),
        Case::new("x * 1", |x, _| x),
        Case::new("x - y - x", |x, y| x - y - x),
        Case::new("-(x + y)", |x, y| -(x + y)),
        Case::new("(x - y) * (x - y)", |x, y| (x - y).pow(2))
            .with_body("d = difference x, y\n    d * d"),
        // Floor and truncating remainder agree on this domain.
        Case::new("x * x % (y * y + 1)", |x, y| x * x % (y * y + 1)),
        // The two i16 endpoints reach i64::MIN and i64::MAX exactly.
        Case::new("x * 281474976710656", |x, _| x << 48),
        Case::new("x * 281474976710656 + 281474976710655", |x, _| (x << 48) | ((1_i64 << 48) - 1)),
    ];
    for (a, f) in OPERATORS {
        for (b, g) in OPERATORS {
            for (c, h) in OPERATORS {
                cases.push(Case::new(format!("(x {a} y) {b} (y {c} x)"), move |x, y| {
                    g(f(x, y), h(y, x))
                }));
                cases.push(Case::new(format!("x {a} (y {b} (x {c} y))"), move |x, y| {
                    f(x, g(y, h(x, y)))
                }));
            }
        }
    }
    compare("expressions", &cases, &inputs);
}

#[test]
fn invariant_native_calls_preserve_argument_order_and_all_64_bits() {
    // Cover the signed, unsigned and exact floating-point representation boundaries.
    let values = [
        i64::MIN,
        i64::MIN + 1,
        -(1 << 53) - 1,
        i32::MIN as i64 - 1,
        -1,
        0,
        1,
        i32::MAX as i64 + 1,
        u32::MAX as i64 + 1,
        (1 << 53) + 1,
        i64::MAX - 1,
        i64::MAX,
    ];
    let mut inputs = Vec::new();
    for x in values {
        for y in values {
            // An overflowing C subtraction would invalidate the comparison.
            if y.checked_sub(x).is_some() {
                inputs.push((x, y));
            }
        }
    }
    let cases = [
        Case::new("y - x", |x, y| y - x).with_body("difference y, x"),
        Case::new("y - x", |x, y| y - x).with_body("difference y=x, x=y"),
        Case::new("y", |_, y| y).with_body("d = difference y, x\n    return d + x"),
    ];
    compare("calls", &cases, &inputs);
}

fn compare(label: &str, cases: &[Case], inputs: &[(i64, i64)]) {
    assert!(!cases.is_empty() && !inputs.is_empty());
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{label}-{}", process::id()));
    fs::create_dir(&dir).unwrap();
    let mut source = String::from("fn difference x: i64, y: i64 -> i64\n    x - y\n");
    let mut header = format!("#define ROW_COUNT {}\n", inputs.len());
    let mut names = Vec::new();
    for (index, case) in cases.iter().enumerate() {
        let name = format!("scalar_{index}");
        writeln!(source, "fn {name} x: i64, y: i64 -> i64\n    {}", case.body).unwrap();
        writeln!(header, "CASE({name}, {})", case.expression).unwrap();
        names.push(name);
    }
    let hir = analyze(&source).unwrap();
    let jit = compile_jit(&hir).unwrap();
    fs::write(dir.join("zop.o"), compile_object(&hir).unwrap()).unwrap();
    fs::write(dir.join("cases.inc"), header).unwrap();

    let mut rows = BufWriter::new(File::create(dir.join("rows")).unwrap());
    for &(x, y) in inputs {
        rows.write_all(&x.to_ne_bytes()).unwrap();
        rows.write_all(&y.to_ne_bytes()).unwrap();
        for (name, case) in names.iter().zip(cases) {
            let expected = (case.evaluate)(x, y);
            let actual = jit.invoke_i64(name, &[x, y]).unwrap();
            assert_eq!(actual, expected, "JIT: {} at x={x}, y={y}", case.body);
            rows.write_all(&expected.to_ne_bytes()).unwrap();
        }
    }
    rows.flush().unwrap();
    eprintln!("{label}: {} functions × {} input pairs", cases.len(), inputs.len());

    let driver = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/scalar.c");
    for (compiler, language, standard) in [("clang", "c", "c17"), ("clang++", "c++", "c++20")] {
        let status = Command::new(compiler)
            .current_dir(&dir)
            .args(["-O2", "-ftrapv", "-Wall", "-Werror", "-I.", "-x", language])
            .arg(format!("-std={standard}"))
            .arg(&driver)
            .args(["-x", "none", "zop.o", "-o", language])
            .status()
            .unwrap();
        assert!(status.success(), "{compiler} failed to link: {status}");
        let status = Command::new(dir.join(language))
            .stdin(File::open(dir.join("rows")).unwrap())
            .status()
            .unwrap();
        assert!(status.success(), "{language} differential check failed: {status}");
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn invariant_floor_division_and_modulo_agree_for_both_signs() {
    let values = (i8::MIN..=i8::MAX).map(i64::from).chain([i64::MIN, i64::MAX]);
    let inputs = values
        .clone()
        .flat_map(|x| values.clone().filter_map(move |y| x.checked_div(y).map(|_| (x, y))))
        .collect::<Vec<_>>();

    // C and C++ divide toward zero. Rust instead starts from the nonnegative
    // Euclidean remainder and reconstructs the quotient in widened arithmetic.
    let adjust = "((x % y != 0) && ((x < 0) != (y < 0)))";
    let cases = [
        Case::new(format!("(x % y) + ({adjust} ? y : 0)"), floor_modulo).with_body("x % y"),
        Case::new(format!("(x / y) - {adjust}"), |x, y| {
            ((i128::from(x) - i128::from(floor_modulo(x, y))) / i128::from(y)) as i64
        })
        .with_body("x // y"),
    ];
    compare("floor", &cases, &inputs);
}

fn floor_modulo(x: i64, y: i64) -> i64 {
    let r = x.rem_euclid(y);
    if r != 0 && y < 0 { r + y } else { r }
}

// A trap terminates its process. Keep each JIT invocation in a child so
// the suite distinguishes the expected Cranelift trap from a panic or exit.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn invariant_overflow_survives_optimization_and_discarded_results() {
    use std::os::unix::process::ExitStatusExt;
    const SIGILL: i32 = 4;
    const CASES: &[(&str, i64, i64)] = &[
        ("x + y", i64::MAX, 1),
        ("x - y", i64::MIN, 1),
        ("x * y", i64::MAX, 2),
        ("-x", i64::MIN, 0),
        ("x + y - y", i64::MAX, 1),
        ("x + 1\n    4", i64::MAX, 0),
        ("x * y\n    4", i64::MIN, -1),
        ("x // y", 1, 0),
        ("x % y", i64::MIN, -1),
    ];
    if let Ok(index) = std::env::var("ZOP_TRAP_CASE") {
        let (body, x, y) = CASES[index.parse::<usize>().unwrap()];
        let hir = analyze(&format!("fn probe x: i64, y: i64 -> i64\n    {body}\n")).unwrap();
        let jit = compile_jit(&hir).unwrap();
        let value = jit.invoke_i64("probe", &[x, y]).unwrap();
        panic!("{body} unexpectedly returned {value}");
    }
    for (i, (body, _, _)) in CASES.iter().enumerate() {
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "invariant_overflow_survives_optimization_and_discarded_results"])
            .env("ZOP_TRAP_CASE", i.to_string())
            .output()
            .unwrap();
        assert_eq!(output.status.signal(), Some(SIGILL), "{body}: {output:?}");
    }
}

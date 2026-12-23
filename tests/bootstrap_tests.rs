// Copyright (c) 2024-2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

//! Exercise the bootstrap as a user would, from the stage-zero binary to
//! compiling new programs with the independently rebuilt Zop compiler.

use std::{
    fs,
    path::Path,
    process::{self, Command, Output},
};

#[test]
fn invariant_self_hosting_reaches_a_fixed_point_and_runs_new_programs() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("bootstrap-{}", process::id()));
    fs::create_dir(&dir).unwrap();
    run(Command::new("tools/bootstrap.sh").arg(&dir).args([
        "--seed",
        env!("CARGO_BIN_EXE_zop"),
        env!("CARGO_BIN_EXE_zop-codegen"),
    ]));

    // An installed compiler must also rebuild itself after the Rust seed is gone.
    let next = dir.join("next");
    run(Command::new("tools/bootstrap.sh").arg(&next).arg("--from").arg(&dir));
    assert_eq!(fs::read(dir.join("zopc")).unwrap(), fs::read(next.join("zopc")).unwrap());

    let zop = next.join("zop");
    let ir = run(Command::new(&zop).args(["emit-mlir", "examples/fibonacci.zop"]));
    let ir = String::from_utf8(ir.stdout).unwrap();
    for operation in ["func.func @z_fib", "cf.cond_br", "arith.addi", "func.call @z_fib"] {
        assert!(ir.contains(operation), "missing {operation}");
    }
    let output = run(Command::new(&zop).args(["run", "examples/fibonacci.zop"]));
    assert_eq!(output.stdout, b"0\n1\n1\n2\n3\n5\n8\n13\n21\n34\n");
    // Check a source the two native pipelines share, including a command-style call.
    let example = include_str!("../examples/answer.zop");
    let module = zop::frontend::analyze(example).unwrap();
    let native = zop::backend::compile_jit(&module).unwrap().invoke_i64("answer", &[]).unwrap();
    assert_eq!(native, 42);
    let path = dir.join("answer.zop");
    fs::write(&path, format!("{example}\nfn main -> i64\n    write(number(answer()))\n    0\n"))
        .unwrap();
    assert_eq!(run(Command::new(&zop).arg("run").arg(path)).stdout, native.to_string().as_bytes());
    let records = run(Command::new(&zop).args(["run", "examples/records.zop"]));
    assert_eq!(records.stdout, b"ok 7");
    check_types(&zop, &dir);
    check_execution(&zop, &dir);
    check_division(&zop, &dir);
    check_shadow(&zop, &dir);
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    check_arm64(&next, &dir);
    check_disagreement(&dir.join("zop"), &dir);
    check_rejections(&zop, &dir);

    // Interpreting the checked program must not invoke the native pipeline.
    let hir = run(Command::new(&zop).args(["emit-hir", "examples/fibonacci.zop"]));
    let reference = run(Command::new(&zop).args(["interpret", "examples/fibonacci.zop"]));
    // A missing code generator must leave an existing executable alone.
    fs::remove_file(next.join("zop-codegen")).unwrap();
    assert_eq!(
        run(Command::new(&zop).args(["emit-hir", "examples/fibonacci.zop"])).stdout,
        hir.stdout
    );
    assert_eq!(
        run(Command::new(&zop).args(["interpret", "examples/fibonacci.zop"])).stdout,
        reference.stdout
    );
    let destination = dir.join("previous");
    fs::write(&destination, b"previous").unwrap();
    let result = Command::new(&zop)
        .args(["build", "examples/fibonacci.zop", "-o"])
        .arg(&destination)
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("zop-codegen"));
    assert_eq!(fs::read(destination).unwrap(), b"previous");
    fs::remove_dir_all(dir).unwrap();
}

fn run(command: &mut Command) -> Output {
    let output = command.output().unwrap();
    assert!(output.status.success(), "{command:?}: {}", String::from_utf8_lossy(&output.stderr));
    output
}

fn check_execution(zop: &Path, dir: &Path) {
    let source = dir.join("caller.zop");
    let program = dir.join("caller");
    fs::write(
        &source,
        r#"fn main -> i64
    counter = cell(0)
    if false and advance(counter) == 0
        return 1
    if true or advance(counter) == 0
        write(number(subtract(advance(counter), advance(counter))))
    write("\n")
    if get(counter) != 2
        return 1
    write(number(-9223372036854775808))
    write("\n")
    if even(12)
        write("even\n")
    else
        return 1
    return 0

fn subtract left: i64, right: i64 -> i64
    left - right

fn advance counter: Cell -> i64
    set(counter, get(counter) + 1)
    return get(counter)

fn even n: i64 -> bool
    if n == 0
        return true
    return odd(n - 1)

fn odd n: i64 -> bool
    if n == 0
        return false
    return even(n - 1)
"#,
    )
    .unwrap();
    run(Command::new(zop).arg("build").arg(&source).arg("-o").arg(&program));
    let result = run(&mut Command::new(&program));
    assert_eq!(result.stdout, b"-1\n-9223372036854775808\neven\n");
}

// Verify the mathematical identity at a wider width. Rust's signed division
// rounds in a different direction for negative non-integral quotients.
fn check_division(zop: &Path, dir: &Path) {
    let source = dir.join("floor.zop");
    // Separate processes bound the reference interpreter's process arena.
    let mut text = String::new();
    for start in (-128..128).step_by(32) {
        let end = start + 32;
        let edges = if end == 128 {
            "    pair(-9223372036854775808, 3)\n    pair(9223372036854775807, -9223372036854775808)\n"
        } else {
            ""
        };
        fs::write(
            &source,
            format!(
                r#"fn pair a: i64, b: i64
    write(number(a // b))
    write(" ")
    write(number(a % b))
    write("\n")

fn main -> i64
    a = {start}
    while a < {end}
        b = -128
        while b < 128
            if b != 0
                pair(a, b)
            b = b + 1
        a = a + 1
{edges}    return 0
"#
            ),
        )
        .unwrap();
        let output = run(Command::new(zop).arg("shadow").arg(&source));
        text.push_str(std::str::from_utf8(&output.stdout).unwrap());
    }
    let mut rows = text.lines();
    let values = i8::MIN..=i8::MAX;
    let pairs = values.clone().flat_map(|a| {
        values.clone().filter(|&b| b != 0).map(move |b| (i64::from(a), i64::from(b)))
    });
    for (a, b) in pairs.chain([(i64::MIN, 3), (i64::MAX, i64::MIN)]) {
        let (q, r) = rows.next().unwrap().split_once(' ').unwrap();
        let q = i128::from(q.parse::<i64>().unwrap());
        let r = i128::from(r.parse::<i64>().unwrap());
        let b = i128::from(b);
        assert_eq!(i128::from(a), b * q + r, "{a} // {b}");
        assert!(r.abs() < b.abs() && (r == 0 || r.signum() == b.signum()), "{a} % {b} = {r}");
    }
    assert_eq!(rows.next(), None);
}

fn check_rejections(zop: &Path, dir: &Path) {
    let source = dir.join("invalid.zop");
    let deep = format!("{}0{}", "(".repeat(10_000), ")".repeat(10_000));
    for (body, diagnostic) in [
        ("missing()", "unknown name"),
        ("if 1\n        return 1\n    return 0", "expected bool"),
        ("x = 1\n    x = false\n    return 0", "expected i64"),
        ("if true\n        x = 1\n    return x", "unknown name"),
        ("false = 1\n    return 0", "reserved name"),
        ("number()", "expected expression"),
        ("9223372036854775808", "integer out of range"),
        ("x = 1", "missing return"),
        ("return 0\n    write(\"later\")", "unreachable statement"),
        (&deep, "nesting limit"),
    ] {
        fs::write(&source, format!("fn main -> i64\n    {body}\n")).unwrap();
        let output = Command::new(zop).arg("emit-mlir").arg(&source).output().unwrap();
        assert_eq!(output.status.code(), Some(1), "{diagnostic}");
        assert!(output.stdout.is_empty(), "published partial code for {diagnostic}");
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(error.contains(diagnostic) && error.contains("at byte"), "{error}");
    }
}

fn check_types(zop: &Path, dir: &Path) {
    let path = dir.join("types.zop");
    for (body, diagnostic) in [
        ("a = A(3)\n    b = B(3)\n    a = b", "expected A"),
        ("x = Point(true)", "expected i64"),
        ("x = Point(1).invalid", "unknown field"),
        ("x = Kind.Missing", "unknown case"),
        ("x = Kind.A == Other.A", "expected Kind"),
        ("x = Kind.A + 2", "expected i64"),
        ("x = A(4) + 1", "expected i64"),
        ("x = Point(1) == Point(1)", "expected i64"),
    ] {
        let source = format!(
            "type A distinct i64\ntype B distinct i64\ntype Point\n    x: i64\ntype Kind\n    case A\ntype Other\n    case A\nfn main -> i64\n    {body}\n    return 0\n"
        );
        fs::write(&path, source).unwrap();
        let output = Command::new(zop).arg("emit-mlir").arg(&path).output().unwrap();
        let error = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{body}: {error}");
        assert!(error.contains(diagnostic), "{body}: {error}");
        assert!(output.stdout.is_empty());
    }
}

fn check_library(zop: &Path, dir: &Path) {
    let entry = dir.join("library.zop");
    let input = dir.join("input bytes");
    fs::write(&input, b"hello\0world\n").unwrap();
    let copy = "from std.io import read_file\n\nfn main io: Io -> i64\n    write io, read_file(io, \"input bytes\")\n\n    0\n";
    fs::write(&entry, copy).unwrap();
    let bytes = run(Command::new(zop).current_dir(dir).arg("run").arg(&entry));
    assert_eq!(bytes.stdout, b"hello\0world\n");

    // Reference execution must never repeat a filesystem operation.
    let refused = Command::new(zop).current_dir(dir).arg("shadow").arg(&entry).output().unwrap();
    assert!(!refused.status.success());
    assert!(refused.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&refused.stderr).contains("unsupported HIR call zop_read_file")
    );

    fs::write(&entry, copy.replace("read_file(io,", "read_file(0,")).unwrap();
    let forged = Command::new(zop).arg("emit-hir").arg(&entry).output().unwrap();
    assert!(!forged.status.success());
    assert!(String::from_utf8_lossy(&forged.stderr).contains("expected Io"));

    fs::write(&entry, copy.replace("read_file(io,", "host_read(io,")).unwrap();
    let private = Command::new(zop).arg("emit-hir").arg(&entry).output().unwrap();
    assert!(!private.status.success());
    assert!(String::from_utf8_lossy(&private.stderr).contains("unknown name"));

    // Child scopes may shadow a parent value with the empty string.
    fs::write(&entry, "fn main -> i64\n    outer = table()\n    put outer, \"key\", \"parent\"\n\n    inner = scope outer\n    write lookup(inner, \"key\")\n    put inner, \"key\", \"\"\n    write lookup(inner, \"key\")\n\n    0\n").unwrap();
    assert_eq!(run(Command::new(zop).arg("shadow").arg(&entry)).stdout, b"parent");
    assert_eq!(
        run(Command::new(zop).args(["shadow", "examples/library.zop"])).stdout,
        b"result 42\n"
    );
}

fn check_module_graph(driver: &Path, dir: &Path) {
    // Both imports reach the same Point definition. One module returns it
    // and the other accepts it as an argument.
    assert_eq!(
        run(Command::new(driver).args(["shadow", "examples/geometry/main.zop"])).stdout,
        b"42\n"
    );

    let root = dir.join("graph");
    fs::create_dir(&root).unwrap();
    let entry = root.join("main.zop");
    let point = "type Point\n    x: i64\n";
    fs::write(root.join("first.zop"), point).unwrap();
    fs::write(root.join("second.zop"), point).unwrap();
    fs::write(
        root.join("producer.zop"),
        "from first import Point\n\nfn make -> Point\n    Point 42\n",
    )
    .unwrap();
    fs::write(
        root.join("consumer.zop"),
        "from second import Point\n\nfn take p: Point -> i64\n    p.x\n",
    )
    .unwrap();
    let program =
        "from producer import make\nfrom consumer import take\n\nfn main -> i64\n    take make()\n";
    fs::write(&entry, program).unwrap();
    let reject = |diagnostic: &str| {
        let r = Command::new(driver).arg("emit-hir").arg(&entry).output().unwrap();
        assert_eq!(r.status.code(), Some(1), "{r:?}");
        assert!(r.stdout.is_empty());
        assert!(String::from_utf8_lossy(&r.stderr).contains(diagnostic), "{r:?}");
    };
    reject("expected second.Point");

    fs::write(
        root.join("consumer.zop"),
        "from first import Point\n\nfn take p: Point -> i64\n    p.x\n",
    )
    .unwrap();
    // No direct import of first in the entry file. The driver must discover it.
    assert_eq!(run(Command::new(driver).arg("shadow").arg(&entry)).stdout, b"");

    fs::write(&entry, program.replace("import make", "import make, Point")).unwrap();
    reject("unknown import");
    fs::write(&entry, program).unwrap();
    fs::write(root.join("first.zop"), "from producer import make\n").unwrap();
    reject("cyclic import");
}

fn check_modules(driver: &Path, dir: &Path) {
    check_module_graph(driver, dir);
    check_library(driver, dir);
    let entry = dir.join("import test.zop");
    fs::write(
        dir.join("a.zop"),
        "fn helper x: i64 -> i64\n    x + 1\nfn inc x: i64 -> i64\n    helper x",
    )
    .unwrap();
    fs::write(
        dir.join("b.zop"),
        "fn helper x: i64 -> i64\n    x * 2\nfn twice x: i64 -> i64\n    helper x\n",
    )
    .unwrap();
    fs::write(dir.join("ambient.zop"), "fn leak\n    write \"unbound\"\n").unwrap();
    let program = "from a import inc\nfrom b import twice\nfn main io: Io -> i64\n    write io, number(twice(inc(20)))\n    0\n";
    fs::write(&entry, program).unwrap();
    assert_eq!(run(Command::new(driver).arg("shadow").arg(&entry)).stdout, b"42");
    assert_eq!(
        run(Command::new(driver).args(["shadow", "examples/imports/main.zop"])).stdout,
        b"hello, Zop!\n"
    );
    for (replace, with, diagnostic) in [
        ("twice(inc(20))", "helper(1)", "unknown name"),
        ("import inc", "import inc, inc", "duplicate imported name"),
        ("import inc", "import absent", "unknown import"),
        ("from a", "from ../a", "expected identifier"),
        ("from a", "from missing", "cannot open module"),
        ("from a import inc", "from ambient import leak", "expected Io"),
        ("inc(20)", "inc(true)", "expected i64"),
    ] {
        fs::write(&entry, program.replace(replace, with)).unwrap();
        let output = Command::new(driver).arg("emit-hir").arg(&entry).output().unwrap();
        assert!(!output.status.success() && output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains(diagnostic), "{output:?}");
    }

    // A cleanup call at the end of an arm used to return from the driver
    // before the next stage ran. Only a final if can yield the result.
    fs::write(&entry, "fn marker -> i64\n    7\nfn main -> i64\n    if true\n        marker()\n    write \"continued\"\n    if false\n        1\n    else\n        0\n").unwrap();
    assert_eq!(run(Command::new(driver).arg("shadow").arg(&entry)).stdout, b"continued");
}

fn check_arithmetic_failures(zop: &Path, dir: &Path) {
    let source = dir.join("arithmetic.zop");
    for (expression, op, category) in [
        ("9223372036854775807 + 1", "+", "IntegerOverflow"),
        ("-9223372036854775808 - 1", "-", "IntegerOverflow"),
        ("-(-9223372036854775808)", "-(", "IntegerOverflow"),
        ("3037000500 * 3037000500", "*", "IntegerOverflow"),
        ("-9223372036854775808 * -1", "*", "IntegerOverflow"),
        ("1 // 0", "//", "DivideByZero"),
        ("2 % 0", "%", "DivideByZero"),
        ("-9223372036854775808 // -1", "//", "IntegerOverflow"),
        ("-9223372036854775808 % -1", "%", "IntegerOverflow"),
    ] {
        let text = format!(
            "fn main -> i64\n    write \"hidden\"\n\n    write number({expression})\n    0\n"
        );
        let pos = text.rfind(op).unwrap();
        let expected = format!("zop: {category} at byte {pos}\n");
        fs::write(&source, text).unwrap();
        for mode in ["interpret", "run", "shadow"] {
            let result = Command::new(zop).arg(mode).arg(&source).output().unwrap();
            assert_eq!(result.status.code(), Some(101), "{mode}: {expression}: {result:?}");
            assert_eq!(result.stderr, expected.as_bytes(), "{mode}: {expression}");
            assert!(result.stdout.is_empty(), "{mode}: {expression}");
        }
    }

    // The signed minimum is a valid negative product. Status 101 alone
    // is also an ordinary user exit, distinct from a diagnostic.
    fs::write(&source, "fn main -> i64\n    write number(-4611686018427387904 * 2)\n\n    101\n")
        .unwrap();
    assert_eq!(
        run(Command::new(zop).arg("shadow").arg(&source)).stdout,
        i64::MIN.to_string().as_bytes()
    );
}

fn check_shadow(zop: &Path, dir: &Path) {
    check_arithmetic_failures(zop, dir);
    check_modules(zop, dir);
    assert_eq!(
        run(Command::new(zop).args(["shadow", "examples/hello.zop"])).stdout,
        b"hello, Zop!\n"
    );
    let invalid = dir.join("invalid-io.zop");
    for (body, diagnostic) in [
        ("write \"unbound\"", "expected Io"),
        ("write 0, \"forged\"", "expected Io"),
        ("main io", "only process entry"),
        ("option 0", "expected Io"),
    ] {
        fs::write(&invalid, format!("fn main io: Io -> i64\n    {body}\n    0\n")).unwrap();
        let failed = Command::new(zop).arg("emit-hir").arg(&invalid).output().unwrap();
        assert_eq!(failed.status.code(), Some(1));
        assert!(failed.stdout.is_empty());
        assert!(String::from_utf8_lossy(&failed.stderr).contains(diagnostic), "{failed:?}");
    }
    let source = dir.join("lazy.zop");
    fs::write(
        &source,
        r#"fn main -> i64
    if false and 1 // 0 == 1
        return 3
    write(number(-7 % 3))
    return 0
"#,
    )
    .unwrap();
    let tape = run(Command::new(zop).arg("emit-hir").arg(&source));
    let text = std::str::from_utf8(&tape.stdout).unwrap();
    assert!(text.contains("FloorModulo ") && text.contains("FloorDivide "));
    assert!(!text.contains("arith.") && !text.contains("memref."));
    for mode in ["interpret", "shadow"] {
        assert_eq!(run(Command::new(zop).arg(mode).arg(&source)).stdout, b"2");
    }
    assert_eq!(
        run(Command::new(zop).args(["shadow", "examples/fibonacci.zop"])).stdout,
        b"0\n1\n1\n2\n3\n5\n8\n13\n21\n34\n"
    );
    assert_eq!(run(Command::new(zop).args(["shadow", "examples/records.zop"])).stdout, b"ok 7");
}

fn check_disagreement(zop: &Path, dir: &Path) {
    // Both processes return success. The output alone must veto parity.
    let wrong = dir.join("wrong.zop");
    let interpreter = dir.join("zopi");
    fs::write(&wrong, "fn main -> i64\n    write(\"wrong\")\n    return 0\n").unwrap();
    run(Command::new(zop).arg("build").arg(&wrong).arg("-o").arg(&interpreter));
    let shadow = Command::new(zop).args(["shadow", "examples/fibonacci.zop"]).output().unwrap();
    assert_eq!(shadow.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&shadow.stderr).contains("shadow mismatch"));
    assert!(shadow.stdout.is_empty());

    // A matching status is insufficient when the interpreter reports
    // a different arithmetic failure from native code.
    fs::write(&wrong, "fn main -> i64\n    1 // 0\n").unwrap();
    run(Command::new(zop).arg("build").arg(&wrong).arg("-o").arg(&interpreter));
    fs::write(&wrong, "fn main -> i64\n    9223372036854775807 + 1\n").unwrap();
    let shadow = Command::new(zop).arg("shadow").arg(&wrong).output().unwrap();
    assert_eq!(shadow.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&shadow.stderr).contains("shadow mismatch"));
    assert!(shadow.stdout.is_empty());
}

// Compare the native compiler against its MLIR-built seed, then rebuild in
// a new directory containing neither the Rust code generator nor C sources.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn check_arm64(seed: &Path, dir: &Path) {
    let first = dir.join("arm64");
    let next = dir.join("rebuilt");
    run(Command::new("tools/bootstrap-arm64.sh").arg(&first).arg("--seed").arg(seed));
    let seed_only = dir.join("seed-only");
    fs::create_dir(&seed_only).unwrap();
    for tool in ["zopc", "zop-as"] {
        fs::copy(first.join(tool), seed_only.join(tool)).unwrap();
    }
    run(Command::new("tools/bootstrap-arm64.sh")
        .arg(&next)
        .arg("--from")
        .arg(&seed_only)
        .env("PATH", "/usr/bin:/bin"));
    // A native installation can rebuild in place with no shell, runtime
    // object, interpreter or Rust/MLIR tools in its input directory.
    let native = seed_only.join("zop-arm64");
    fs::copy(first.join("zop-arm64"), &native).unwrap();
    run(Command::new(&native)
        .args(["bootstrap", "bootstrap", "-o"])
        .arg(&seed_only)
        .env("PATH", ""));
    for tool in ["zopc", "zop-as", "zopi", "runtime.o", "zop-arm64"] {
        assert_eq!(
            fs::read(first.join(tool)).unwrap(),
            fs::read(seed_only.join(tool)).unwrap(),
            "{tool} rebuilt by Zop"
        );
        assert_eq!(
            fs::read(first.join(tool)).unwrap(),
            fs::read(next.join(tool)).unwrap(),
            "{tool}"
        );
    }
    assert!(!next.join("zop-codegen").exists());

    let driver = next.join("zop-arm64");
    for source in ["bootstrap/compiler.zop", "examples/fibonacci.zop", "examples/records.zop"] {
        let reference = run(Command::new(seed.join("zop")).args(["emit-hir", source]));
        let actual = run(Command::new(&driver).args(["emit-hir", source]));
        assert_eq!(actual.stdout, reference.stdout, "{source}");
    }
    check_execution(&driver, &next);
    check_division(&driver, &next);
    check_shadow(&driver, &next);
    check_arm64_frames(&driver, &next);
    check_runtime(&driver, &next);
    check_native_driver(&native, &seed_only);
    check_native_rebuild(&native, &seed_only);
    check_disagreement(&native, &seed_only);

    let invalid = next.join("broken.zop");
    fs::write(&invalid, "fn main -> i64\n    missing()\n").unwrap();
    let rejected = Command::new(&driver).arg("emit-asm").arg(invalid).output().unwrap();
    assert_eq!(rejected.status.code(), Some(1));
    assert!(rejected.stdout.is_empty());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("unknown name"));

    // Losing the Zop emitter must not switch the build to another backend.
    fs::remove_file(next.join("zop-as")).unwrap();
    let result = Command::new(&driver).args(["run", "examples/fibonacci.zop"]).output().unwrap();
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert!(String::from_utf8_lossy(&result.stderr).contains("zop-as"));
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn check_native_driver(driver: &Path, dir: &Path) {
    use std::os::unix::fs::symlink;

    // Both paths contain shell syntax. The installed driver must find its
    // siblings even through an alias and pass every path as one argument.
    let alias = dir.join("bin").join("zop");
    fs::create_dir(alias.parent().unwrap()).unwrap();
    symlink(driver, &alias).unwrap();
    let source = dir.join("a $source; 'file'.zop");
    let output = dir.join("program $(unused)");
    fs::write(&source, "fn main -> i64\n    write \"agreed\"\n    127\n").unwrap();
    let compared = run(Command::new(&alias).arg("shadow").arg(&source).env("PATH", ""));
    assert_eq!(compared.stdout, b"agreed");
    run(Command::new(driver).arg("build").arg(&source).arg("-o").arg(&output));
    let previous = fs::read(&output).unwrap();
    let result = Command::new(&output).output().unwrap();
    assert_eq!(result.status.code(), Some(127));
    assert_eq!(result.stdout, b"agreed");

    // Neither raw addresses nor process creation belong to user programs.
    fs::write(&source, "fn main -> i64\n    posix_spawn 0, 0, 0, 0, 0, 0\n").unwrap();
    let rejected =
        Command::new(driver).arg("build").arg(&source).arg("-o").arg(&output).output().unwrap();
    assert_eq!(rejected.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("unknown name"));
    assert!(rejected.stdout.is_empty());
    assert_eq!(fs::read(&output).unwrap(), previous);
    assert!(!fs::read_dir(dir).unwrap().any(|entry| {
        let name = entry.unwrap().file_name();
        let name = name.to_string_lossy();
        name.starts_with(".zop.") || name.starts_with(".bootstrap.")
    }));
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn check_native_rebuild(driver: &Path, dir: &Path) {
    let sources = dir.join("edited sources");
    let out = dir.join("new install");
    fs::create_dir(&sources).unwrap();
    for entry in fs::read_dir("bootstrap").unwrap() {
        let entry = entry.unwrap();
        if entry.path().extension().is_some_and(|ext| ext == "zop") {
            fs::copy(entry.path(), sources.join(entry.file_name())).unwrap();
        }
    }
    let rebuild = || {
        let mut cmd = Command::new(driver);
        cmd.arg("bootstrap").arg(&sources).arg("-o").arg(&out).env("PATH", "");
        cmd
    };

    // A real edit to the emitter changes the initial assembly. The next two
    // translations must agree, and the installed tool must contain the edit.
    let emitter = sources.join("arm64.zop");
    let original = fs::read_to_string(&emitter).unwrap();
    let edited =
        original.replace("    emit \".text\"", "    emit \".text\"\n    emit \"// rebuilt\"");
    fs::write(&emitter, edited).unwrap();
    run(&mut rebuild());
    let asm = run(Command::new(out.join("zop-arm64")).args(["emit-asm", "examples/records.zop"]));
    assert!(String::from_utf8_lossy(&asm.stdout).contains("// rebuilt"));
    let installed = fs::read(out.join("zop-as")).unwrap();

    // This emitter rewrites the literal in its own condition. On the next
    // generation it no longer recognizes the original spelling.
    let unstable = original.replace(
        "    text = string_value token",
        "    text = string_value token\n    if same text, \"generation one\"\n        text = \"generation two\"",
    );
    fs::write(&emitter, unstable).unwrap();
    let failed = rebuild().output().unwrap();
    assert_eq!(failed.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&failed.stderr).contains("bootstrap mismatch in zop-as.s"));
    assert!(failed.stdout.is_empty());
    assert_eq!(fs::read(out.join("zop-as")).unwrap(), installed);
    assert_eq!(fs::read_dir(out).unwrap().count(), 6);
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn check_arm64_frames(driver: &Path, dir: &Path) {
    let source = dir.join("frames.zop");
    // More than one page of live stack slots and all eight argument registers.
    let mut text = String::from("fn main -> i64\n    a = 0\n");
    text.push_str(&"    a = a + 1\n".repeat(300));
    text.push_str(
        r#"    write number(pick(a, 1, 2, 3, 4, 5, 6, 7))
    0

fn pick a: i64, b: i64, c: i64, d: i64, e: i64, f: i64, g: i64, h: i64 -> i64
    a - h
"#,
    );
    fs::write(&source, text).unwrap();
    assert_eq!(run(Command::new(driver).arg("shadow").arg(&source)).stdout, b"293");
    fs::write(&source, "fn main -> i64\n    0\nfn many a: i64, b: i64, c: i64, d: i64, e: i64, f: i64, g: i64, h: i64, i: i64 -> i64\n    i\n").unwrap();
    let rejected = Command::new(driver).arg("emit-asm").arg(&source).output().unwrap();
    assert!(!rejected.status.success());
    assert!(rejected.stdout.is_empty());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("eight arguments"));
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn check_runtime(driver: &Path, dir: &Path) {
    use std::fs::File;
    let source = dir.join("runtime-test.zop");
    let input = dir.join("input");
    let exe = dir.join("runtime-test");
    let bytes = (0..=255u8).cycle().take(65537).collect::<Vec<_>>();
    fs::write(&input, &bytes).unwrap();
    fs::write(
        &source,
        r#"fn main -> i64
    s = input()
    if byte(s, 255) != 255 or not same(option(), "test")
        return 1
    write join(slice(s, 0, 4096), slice(s, 4096, size(s)))
    write number(-9223372036854775808)
    write number(9223372036854775807)
    write number(0)
    return 0
"#,
    )
    .unwrap();
    run(Command::new(driver).arg("build").arg(&source).arg("-o").arg(&exe));
    let result = run(Command::new(&exe).arg("test").stdin(File::open(input).unwrap()));
    let mut expected = bytes;
    expected.extend_from_slice(format!("{}{}0", i64::MIN, i64::MAX).as_bytes());
    assert_eq!(result.stdout, expected);

    fs::write(&source, "fn main -> i64\n    rt_word 0\n").unwrap();
    let rejected = Command::new(driver).arg("emit-hir").arg(&source).output().unwrap();
    assert_eq!(rejected.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("unknown name"));
    assert!(rejected.stdout.is_empty());

    fs::write(&source, "fn main -> i64\n    write \"partial\"\n    byte \"x\", 1\n").unwrap();
    let failed = Command::new(driver).arg("run").arg(&source).output().unwrap();
    assert_eq!(failed.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&failed.stderr).contains("byte index out of range"));
    assert!(failed.stdout.is_empty());
}

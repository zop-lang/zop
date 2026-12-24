// Copyright (c) 2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

// Run with the absolute or relative path to a compiled bootstrap/javascript.zop.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const compiler = process.argv[2];
if (!compiler) throw new Error("usage: node tests/js-port/test.mjs <zop-js>");

function compile(input, failure) {
    const result = spawnSync(compiler, [], { input, encoding: "utf8" });
    if (result.error) throw result.error;
    assert.equal(result.status, failure ? 1 : 0, result.stderr || input);
    if (failure) {
        assert.match(result.stderr, failure);
        assert.equal(result.stdout, "");
    } else {
        assert.equal(result.stderr, "");
    }
    return result.stdout;
}

async function load(text) {
    return import(`data:text/javascript;base64,${Buffer.from(text).toString("base64")}`);
}

test("the benchmark compiles to the same ES module across builds", async () => {
    const path = new URL("../../benchmarks/javascript/affine.zop", import.meta.url);
    const input = readFileSync(path, "utf8") + "\nfn apply value: f64 -> f64\n    affine value, 2, 1\n";
    const output = compile(input);
    assert.equal(output, `function b0(l0, l1, l2) {
    return l0 * l1 + l2;
}

function b1(l0) {
    return b0(l0, 2, 1);
}

export { b0 as affine, b1 as apply };
`);
    assert.equal(compile(input), output);
    const { affine, apply } = await load(output);
    assert.equal(apply(20.5), 42);
    for (let i = 0; i < 1024; i++) {
        const x = i / 7 + 0.25;
        assert.equal(affine(x, 1.25, 0.5), x * 1.25 + 0.5);
    }
});

test("scalar widths, grouping, short circuit, locals and strings", async () => {
    const output = compile(`fn step left: i32, right: i32 -> i32
    left * right + 1

fn negate value: i32 -> i32
    -(-value)

fn compute x: f64, y: f64, z: f64 -> f64
    tmp = x - (y - z)
    tmp = tmp / 2
    return tmp

fn valid(
    n: i32,
    enabled: bool,
) -> bool
    enabled and not (n < 0) or n == -5

fn text -> str
    "héllo \\"world\\"\\n"
`);
    assert.match(output, /return Math\.imul\(l0, l1\) \+ 1 \| 0;/);
    assert.ok(output.includes("return -(-l0 | 0) | 0;"));
    const mod = await load(output);
    assert.equal(mod.step(2147483647, 2147483647), 2);
    assert.equal(mod.negate(-2147483648), -2147483648);
    assert.equal(mod.compute(12, 5, 1), 4);
    assert.equal(mod.valid(-5, false), true);
    assert.equal(mod.valid(1, false), false);
    assert.equal(mod.valid(0, true), true);
    assert.equal(mod.text(), 'héllo "world"\n');
});

test("named calls preserve source evaluation order and resolve forward declarations", async () => {
    const output = compile(`fn main -> f64
    observe() + 1
    subtract right=id(2), left=id(5)
fn id value: f64 -> f64
    value
fn subtract left: f64, right: f64 -> f64
    left - right
fn observe -> f64
    1.0
`);
    assert.ok(output.includes("b3() + 1;"));
    assert.ok(output.includes("return (t0 = b1(2), t1 = b1(5), b2(t1, t0));"));
    assert.equal((await load(output)).main(), 3);
});

test("reordered calls stay inside a short-circuit guard", async () => {
    const output = compile(`fn guarded enabled: bool -> bool
    enabled and compare second=again(), first=1
fn compare first: i32, second: i32 -> bool
    first != second
fn again -> i32
    again()
fn identity x: i32 -> i32
    x
fn negative -> i32
    identity(-1)
`);
    const mod = await load(output);
    assert.equal(mod.guarded(false), false);
    assert.equal(mod.negative(), -1);
});

test("empty and unit functions are valid modules", async () => {
    assert.equal(compile("# an empty module\n"), "export {};\n");
    const mod = await load(compile("fn noop\n    return\nfn invoke\n    noop()\n"));
    assert.equal(mod.invoke(), undefined);
});

test("constants retain their numeric semantics", async () => {
    const output = compile(`fn integer -> i32
    20 + 22
fn fraction -> f64
    6.0 / 4.0
fn huge -> f64
    1.0e100
fn zero -> f64
    -0.0
fn smallest -> i32
    -2147483648
fn wide -> f64
    1267650600228229401496703205376
fn max_finite -> f64
    1.7976931348623157e308
fn negated -> f64
    -(0 - 0)
fn nested -> f64
    -(-0.0)
`);
    for (const value of ["42", "1.5", "1e+100", "-0"]) {
        assert.ok(output.includes(`return ${value};`), output);
    }
    const mod = await load(output);
    assert.equal(mod.integer(), 42);
    assert.equal(mod.fraction(), 1.5);
    assert.equal(mod.huge(), 1e100);
    assert.equal(mod.zero(), -0);
    assert.equal(mod.smallest(), -2147483648);
    assert.equal(mod.wide(), 2 ** 100);
    assert.equal(mod.max_finite(), Number.MAX_VALUE);
    assert.equal(mod.negated(), -0);
    assert.equal(mod.nested(), 0);
});

test("failed translation never publishes a partial module", () => {
    const prefix = "fn ok -> bool\n    true\n";
    for (const [invalid, message] of [
        ["kn kernel x: f64 -> f64\n    x", /J0001/],
        ["fn f x: i64 -> i64\n    x", /J0002.*WebAssembly/],
        ["fn f x: f32 -> f32\n    x", /J0002/],
        ["fn f x: i32 -> i32\n    x % 2", /J0002/],
        ["fn f x: i32 -> i32\n    x // 2", /J0002/],
        ["fn f -> i32\n    2147483647 + 1", /S0009/],
        ["fn f -> f64\n    1.2e309", /S0009/],
        ["fn f -> f64\n    1.7976931348623159e308", /S0009/],
        ["fn f -> f64\n    x = 1 + 1.0\n    x", /S0004/],
        ["fn f\n    g()\nfn g\n    f()", /S0010/],
        ["fn f\n    f()", /S0010/],
        ["fn f -> f64\n    9007199254740993", /S0009/],
        ["fn f -> bool\n    missing()", /S0002/],
        ["fn f -> bool\n    ok(1)", /S0006/],
        ["fn f x: i32 -> i32\n    x\nfn g -> i32\n    f -1", /S0002/],
        ["fn f x: bool -> bool\n    f(y=true)", /S0006/],
        ["fn f x: bool, y: bool -> bool\n    f(x=true, x=false)", /S0007/],
        ["fn f -> bool\n    true\nfn f -> bool\n    false", /S0003/],
        ["fn f -> str\n    \"open", /invalid string/],
        ["fn f -> f64\n    true", /S0004/],
        ["fn f -> f64\n    return 1\n    2", /S0008/],
        ["fn f -> f64\n    x = 1.0\n    x = true\n    x", /S0005/],
        ["fn f -> f64\n    1; alert(1)", /expected end of line/],
    ]) compile(prefix + invalid + "\n", message);
});

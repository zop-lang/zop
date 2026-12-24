#!/usr/bin/env bash
# Copyright (c) 2026 Windsor Nguyen.
# SPDX-License-Identifier: Apache-2.0

# Run the installed tools through their public interfaces. No Rust or LLVM
# development libraries are needed for the native suite.
set -euo pipefail
cd "$(dirname "$0")/../.."
tools=$PWD/.zop
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# Start with three tools and no interpreter, library or runtime object.
mkdir "$tmp/seed"
cp "$tools"/{zop,zopc,zop-as} "$tmp/seed/"
env -i PATH= "$tmp/seed/zop" bootstrap bootstrap -o "$tmp/seed"
for unit in zop zopc zop-as zopi zop-js zop-lsp runtime.o; do
    cmp "$tools/$unit" "$tmp/seed/$unit"
done
diff -r "$tools/lib" "$tmp/seed/lib"

zop="$tmp/seed/zop"
"$zop" check examples/answer.zop
"$zop" test tests/layout.zop
"$zop" test tests/calls.zop
"$zop" test tests/range.zop >"$tmp/count"
printf '97531' | cmp - "$tmp/count"
"$zop" test examples/loops.zop >"$tmp/loops"
printf '...\n1357\n973\n' | cmp - "$tmp/loops"
"$zop" build tests/protocol.zop -o "$tmp/transcript"
"$tmp/transcript" | "$zop" lsp | "$tmp/transcript" verify
"$zop" shadow examples/layout.zop >"$tmp/row"
printf '5 4 7 6\n' | cmp - "$tmp/row"

# CLI agreement and program success are different contracts.
printf 'fn main -> i64\n    37\n' >"$tmp/status.zop"
"$zop" shadow "$tmp/status.zop"
status=0
"$zop" test "$tmp/status.zop" || status=$?
test "$status" = 37

reject() {
    local diagnostic=$1
    shift
    if "$zop" "$@" >"$tmp/out" 2>"$tmp/err"; then
        echo "unexpected success: $*" >&2
        exit 1
    fi
    test ! -s "$tmp/out"
    grep -Fq "$diagnostic" "$tmp/err" || { cat "$tmp/err" >&2; exit 1; }
}

printf 'fn main -> i64\n    loop i = 0..true\n        return 1\n\n    0\n' >"$tmp/type.zop"
reject "expected i64" check "$tmp/type.zop"
printf 'fn main -> i64\n    loop i = 0..2\n        i = 0\n\n    0\n' >"$tmp/index.zop"
reject "cannot assign to a loop index" check "$tmp/index.zop"
printf 'fn main -> i64\n    loop i = 0..2\n        write number(i)\n\n    i\n' >"$tmp/scope.zop"
reject "unknown name" check "$tmp/scope.zop"

for literal in 0 -0 +00; do
    printf 'fn main -> i64\n    loop 0..4 step %s\n        return 1\n\n    0\n' "$literal" >"$tmp/zero.zop"
    reject "loop step cannot be zero" check "$tmp/zero.zop"
done
for action in break continue; do
    printf 'fn main -> i64\n    %s\n' "$action" >"$tmp/outside.zop"
    reject "$action outside loop" check "$tmp/outside.zop"
done

# A dynamic zero traps before the first iteration, even on an empty range.
printf 'fn main -> i64\n    write "buffered"\n    n = 0\n    loop 2..2 step n\n        return 1\n\n    0\n' >"$tmp/empty.zop"
status=0
"$zop" shadow "$tmp/empty.zop" >"$tmp/out" 2>"$tmp/err" || status=$?
test "$status" = 101
test ! -s "$tmp/out"
grep -q '^zop: ZeroStep at byte ' "$tmp/err"

for call in 'x=1, x=2' '1, x=2' 'missing=1, y=2' 'x=1, 2'; do
    printf 'fn f x: i64, y: i64 -> i64\n    x - y\nfn main -> i64\n    f %s\n' "$call" >"$tmp/bad.zop"
    reject "argument" check "$tmp/bad.zop"
done
printf 'old' >"$tmp/artifact"
printf 'fn consume x: str -> str\n    x\n' >"$tmp/handle.zop"
reject "object requires i64 parameters" object "$tmp/handle.zop" "$tmp/artifact"
printf 'fn consume -> i64\n    get cell(1)\n' >"$tmp/runtime.zop"
reject "object cannot call" object "$tmp/runtime.zop" "$tmp/artifact"
reject "J0002" javascript examples/answer.zop "$tmp/artifact"
reject "argument" build "$tmp/bad.zop" -o "$tmp/artifact"
printf 'old' | cmp - "$tmp/artifact"
reject "zop-codegen" run-mlir examples/fibonacci.zop

# Changing a generation must invalidate the build before any tool is replaced.
cp -R bootstrap "$tmp/unstable"
sed -i '' '/^    text = string_value token$/a\
    if same text, "generation one"\
        text = "generation two"
' "$tmp/unstable/arm64.zop"
reject "bootstrap mismatch" bootstrap "$tmp/unstable" -o "$tmp/seed"
cmp "$tools/zop-as" "$tmp/seed/zop-as"

rm "$tmp/seed/zop-as"
reject "zop-as" run examples/fibonacci.zop
echo "Native bootstrap and integration checks passed"

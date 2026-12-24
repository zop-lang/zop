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

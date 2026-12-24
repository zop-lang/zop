#!/usr/bin/env bash
# Copyright (c) 2024-2026 Windsor Nguyen.
# SPDX-License-Identifier: Apache-2.0

# Only the trusted seed needs a C translation. Every compiler built here
# takes Zop on stdin and emits MLIR on stdout, including stage 1.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
out=${1-"$root/.zop"}
if (( $# )); then shift; fi
mkdir -p "$out"
work=$(mktemp -d "$out/.build.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
src="$root/bootstrap/compiler.zop"

if (( ! $# )); then
    target=${CARGO_TARGET_DIR:-"$root/target"}
    cargo build --locked --quiet --bins --manifest-path "$root/Cargo.toml" --target-dir "$target"
    set -- --seed "$target/debug/zop" "$target/debug/zop-codegen"
fi
case "$#:$1" in
    3:--seed)
        "$2" seed > "$work/seed.c"
        clang -std=gnu11 -fno-trigraphs -ftrapv -Werror=return-type -Wno-parentheses-equality \
            -I "$root/bootstrap" "$work/seed.c" -o "$work/first"
        cp "$3" "$work/zop-codegen"
        ;;
    2:--from)
        cp "$2/zopc" "$work/first"
        cp "$2/zop-codegen" "$work/zop-codegen"
        ;;
    *) echo "usage: tools/bootstrap.sh [out [--from installed | --seed zop zop-codegen]]" >&2; exit 2 ;;
esac

cp "$root/bootstrap/zop" "$work/"
clang -O2 -std=gnu11 -x c -c "$root/bootstrap/zop.h" -o "$work/runtime.o"
"$work/first" < "$src" > "$work/compiler.mlir"
for stage in 2 3; do
    mkdir "$work/$stage"
    mv "$work/compiler.mlir" "$work/$stage/compiler.mlir"
    # Keep input and output basenames stable for source records and signing.
    (
        cd "$work/$stage"
        ../zop-codegen < compiler.mlir > compiler.o
        clang compiler.o ../runtime.o -o zopc
        ./zopc < "$src" > ../compiler.mlir
    )
done
cmp "$work/2/compiler.mlir" "$work/3/compiler.mlir"
cmp "$work/3/compiler.mlir" "$work/compiler.mlir"
cmp "$work/2/compiler.o" "$work/3/compiler.o"
cmp "$work/2/zopc" "$work/3/zopc"

# The checked stream is interpreted by an ordinary Zop program built with
# the candidate compiler. A missing interpreter invalidates the install.
ln "$work/3/zopc" "$work/zopc"
"$work/zop" emit-mlir "$root/bootstrap/interpreter.zop" > "$work/interpreter.mlir"
"$work/zop-codegen" < "$work/interpreter.mlir" > "$work/interpreter.o"
clang "$work/interpreter.o" "$work/runtime.o" -o "$work/zopi"

if [[ -L $out/lib ]]; then
    echo "invalid library directory" >&2
    exit 1
fi
mkdir -p "$out/lib"
"$work/3/zopc" --library > "$work/library"
while IFS= read -r unit; do
    cp "$root/bootstrap/$unit.zop" "$work/$unit.zop"
    mv "$work/$unit.zop" "$out/lib/"
done < "$work/library"

mv "$work/3/zopc" "$work/zopi" "$work/zop-codegen" "$work/zop" "$work/runtime.o" "$out/"
echo "Stages 2 and 3 match (MLIR, object, executable). Built $out/zop"

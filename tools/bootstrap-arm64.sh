#!/usr/bin/env bash
# Copyright (c) 2024-2026 Windsor Nguyen.
# SPDX-License-Identifier: Apache-2.0

# Each generation compiles the runtime first. Linking all tools with that
# object ensures the next generation exercises the runtime it just built.
set -euo pipefail

if [[ $(uname -sm) != "Darwin arm64" ]]; then
    echo "zop-arm64 requires an Apple Silicon Mac" >&2
    exit 2
fi
if (( $# != 3 )); then
    echo "usage: tools/bootstrap-arm64.sh out {--seed mlir-install | --from arm64-install}" >&2
    exit 2
fi
root=$(cd "$(dirname "$0")/../bootstrap" && pwd)
out=$1
mkdir -p "$out"
work=$(mktemp -d "$out/.arm64.XXXXXXXX")
trap 'rm -rf "$work"' EXIT

cp "$root/compiler.zop" "$work/zopc.zop"
cat "$root/tape.zop" "$root/arm64.zop" > "$work/zop-as.zop"
cat "$root/tape.zop" "$root/interpreter.zop" > "$work/zopi.zop"
cp "$root/runtime.zop" "$work/runtime.zop"
mkdir "$work/1"
case "$2" in
    --seed)
        "$3/zop" build "$work/zopc.zop" -o "$work/1/zopc"
        "$3/zop" build "$work/zop-as.zop" -o "$work/1/zop-as"
        ;;
    --from) cp "$3/zopc" "$3/zop-as" "$work/1/" ;;
    *) echo "expected --seed or --from" >&2; exit 2 ;;
esac

for stage in 2 3; do
    mkdir "$work/$stage"
    (
        cd "$work/$stage"
        prev=../$((stage - 1))
        "$prev/zopc" --runtime < ../runtime.zop > runtime.hir
        "$prev/zop-as" --runtime < runtime.hir > runtime.s
        clang -arch arm64 -x assembler -c runtime.s -o runtime.o
        for tool in zopc zop-as zopi; do
            "$prev/zopc" --emit-hir < "../$tool.zop" > "$tool.hir"
            "$prev/zop-as" < "$tool.hir" > "$tool.s"
            clang -arch arm64 -x assembler -c "$tool.s" -o "$tool.o"
            clang -arch arm64 "$tool.o" runtime.o -o "$tool"
        done
    )
done

for unit in runtime zopc zop-as zopi; do
    for suffix in .hir .s .o; do
        cmp "$work/2/$unit$suffix" "$work/3/$unit$suffix"
    done
done
for tool in zopc zop-as zopi; do
    cmp "$work/2/$tool" "$work/3/$tool"
done
cp "$root/zop" "$work/zop-arm64"
mv "$work/3/zopc" "$work/3/zop-as" "$work/3/zopi" "$work/zop-arm64" "$work/3/runtime.o" "$out/"
echo "Stages 2 and 3 match (HIR, assembly, object, executable). Built $out/zop-arm64"

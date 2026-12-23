#!/usr/bin/env bash
# Copyright (c) 2024 Windsor Nguyen.
# SPDX-License-Identifier: Apache-2.0

# Once seeded, each generation builds the frontend, ARM64 emitter and
# interpreter using only the preceding Zop tools and a fixed runtime object.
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
cp "$3/runtime.o" "$work/"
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
        for tool in zopc zop-as zopi; do
            "$prev/zopc" --emit-hir < "../$tool.zop" > "$tool.hir"
            "$prev/zop-as" < "$tool.hir" > "$tool.s"
            clang -arch arm64 -x assembler -c "$tool.s" -o "$tool.o"
            clang -arch arm64 "$tool.o" ../runtime.o -o "$tool"
        done
    )
done

for tool in zopc zop-as zopi; do
    for suffix in .hir .s .o ""; do
        cmp "$work/2/$tool$suffix" "$work/3/$tool$suffix"
    done
done
cp "$root/zop" "$work/zop-arm64"
mv "$work/3/zopc" "$work/3/zop-as" "$work/3/zopi" "$work/zop-arm64" "$work/runtime.o" "$out/"
echo "Stages 2 and 3 match (HIR, assembly, object, executable). Built $out/zop-arm64"

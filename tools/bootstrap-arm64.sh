#!/usr/bin/env bash
# Copyright (c) 2024-2026 Windsor Nguyen.
# SPDX-License-Identifier: Apache-2.0

# Recovery only. Build the first driver from a trusted seed, then let
# bootstrap.zop own every subsequent stage and the fixed-point checks.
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

case "$2" in
    --seed)
        cat "$root/tape.zop" "$root/arm64.zop" > "$work/zop-as.zop"
        "$3/zop" build "$root/compiler.zop" -o "$work/zopc"
        "$3/zop" build "$work/zop-as.zop" -o "$work/zop-as"
        ;;
    --from)
        # The two-tool seed may predate --driver. Teach it the new mode
        # by rebuilding the frontend against a fresh runtime.
        cp "$3/zop-as" "$work/"
        "$3/zopc" --runtime < "$root/runtime.zop" | "$work/zop-as" --runtime > "$work/runtime.s"
        "$3/zopc" --emit-hir < "$root/compiler.zop" | "$work/zop-as" > "$work/compiler.s"
        clang -arch arm64 "$work/compiler.s" "$work/runtime.s" -o "$work/zopc"
        ;;
    *) echo "expected --seed or --from" >&2; exit 2 ;;
esac

cat "$root/runtime.zop" "$root/driver.zop" "$root/bootstrap.zop" |
    "$work/zopc" --driver | "$work/zop-as" --runtime > "$work/driver.s"
clang -arch arm64 "$work/driver.s" -o "$work/zop-arm64"
"$work/zop-arm64" bootstrap "$root" -o "$out"

#!/usr/bin/env bash
# Copyright (c) 2024-2026 Windsor Nguyen.
# SPDX-License-Identifier: Apache-2.0

# A previous two-tool seed cannot know the current build graph. Compile
# just the driver here. bootstrap.zop owns the graph and every comparison.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
if [[ $(uname -sm) != "Darwin arm64" ]]; then
    echo "the native Zop seed requires an Apple Silicon Mac" >&2
    exit 2
fi
if [[ $# != 3 || $2 != --from ]]; then
    echo "usage: tools/bootstrap.sh output --from previous-toolchain" >&2
    exit 2
fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp "$3/zopc" "$3/zop-as" "$work/"
cat "$root"/bootstrap/{runtime,files,driver,bootstrap}.zop |
    "$work/zopc" --driver | "$work/zop-as" --runtime > "$work/driver.s"
clang -arch arm64 "$work/driver.s" -o "$work/zop"
"$work/zop" bootstrap "$root/bootstrap" -o "$1"

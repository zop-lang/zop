#!/usr/bin/env bash
set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
readonly ROOT

node "$ROOT/tests/js-port/test.mjs" "$ROOT/.zop/zop-js"
"$ROOT/.zop/zop" javascript "$ROOT/benchmarks/javascript/affine.zop" | node --input-type=module --check

for source in "$ROOT"/benchmarks/javascript/*.mjs; do
    node --check "$source"
done

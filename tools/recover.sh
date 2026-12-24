#!/usr/bin/env bash
# Copyright (c) 2026 Windsor Nguyen.
# SPDX-License-Identifier: Apache-2.0

# Explicit cold start. Only this path needs the previous Rust and MLIR stack.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
mkdir -p target
tools/reference.sh target/reference
(
    cd target/reference
    tools/bootstrap.sh .zop
    tools/bootstrap-arm64.sh .zop/arm64 --seed .zop
)
tools/bootstrap.sh .zop --from target/reference/.zop/arm64

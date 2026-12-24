#!/usr/bin/env bash
# Copyright (c) 2026 Windsor Nguyen.
# SPDX-License-Identifier: Apache-2.0

# Run after tools/recover.sh. Only the test processes and run-mlir use
# the old toolchain. The installed compiler never searches for a seed.
set -euo pipefail
cd "$(dirname "$0")/../.."
root=$PWD
export ZOP_NATIVE="$root/.zop/zop"
export ZOP_LSP="$root/.zop/zop-lsp"
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-"$root/target/reference/target"}
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/reference.sh "$tmp/source"
cd "$tmp/source"
cp "$root/tests/oracles/scalar.rs" tests/native_scalar.rs
cp "$root/tests/fixtures/scalar.c" tests/fixtures/
cat tests/bootstrap_tests.rs "$root/tests/oracles/driver.rs" >tests/native_driver.rs
cp "$root/conformance/web/profile.toml" conformance/web/
cp "$root/conformance/web/fixtures/reference-affine.wgsl" conformance/web/fixtures/
# Reuse the original clients, changing only the server and fixture roots.
ln -s "$root" current
sed -e 's/env!("CARGO_BIN_EXE_zop-lsp")/env!("ZOP_LSP")/' \
    -e 's|include_str!("../../../|include_str!("../../../current/|g' \
    editors/lsp/tests/protocol.rs >editors/lsp/tests/native.rs

cargo test --locked --test native_scalar --test web_conformance_tests -- --nocapture
cargo test --locked --test native_driver -- --exact native_driver_contract
cargo test --locked --manifest-path editors/lsp/Cargo.toml --test native

# Check the same Zop frontend through a second native backend. Keep the
# legacy adapter in the disposable comparison directory.
cd "$root"
cp -R .zop/lib "$tmp/"
cp .zop/{zop,zopc,zop-as,zopi,runtime.o} "$tmp/"
ln -s "$root/target/reference/.zop/zop-codegen" "$tmp/zop-codegen"
for source in examples/{fibonacci,records,hello,library,layout,loops,geometry/main,imports/main}.zop tests/{calls,layout,range}.zop; do
    "$ZOP_NATIVE" test "$source" >"$tmp/native"
    "$tmp/zop" run-mlir "$source" >"$tmp/mlir"
    cmp "$tmp/native" "$tmp/mlir"
done
echo "MLIR, ARM64 and interpreter agree"

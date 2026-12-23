#!/bin/sh
# Copyright (c) 2026 Windsor Nguyen.
# SPDX-License-Identifier: Apache-2.0
set -eu

cd "$(dirname "$0")"
out=$PWD/dist/zop
mkdir -p "$out/parser" "$out/queries/zop"
cp -R plugin ftplugin lsp "$out/"
cp ../../LICENSE ../../NOTICE "$out/"

cd ../tree-sitter-zop
tree-sitter generate --abi 14
tree-sitter build -o "$out/parser/zop.so"
cp queries/highlights.scm "$out/queries/zop/"

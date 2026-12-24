#!/bin/sh
# Copyright (c) 2026 Windsor Nguyen.
# SPDX-License-Identifier: Apache-2.0
# Install this unpacked, verified archive into a fresh directory.
set -eu
if [ "$#" != 1 ]; then
    echo "usage: sh install.sh new-directory" >&2
    exit 2
fi
mkdir "$1"
out=$(cd "$1" && pwd)
cd "$(dirname "$0")"
cp -R zop zopc zop-as zopi zop-js zop-lsp runtime.o lib "$out/"
"$out/zop" --version
printf 'Add %s to PATH. Keep the tools and lib/ together.\n' "$out"

#!/usr/bin/env bash
# Copyright (c) 2026 Windsor Nguyen.
# SPDX-License-Identifier: Apache-2.0

# Fetch the unmodified font and both license files as one verified set.
set -euo pipefail
cd "$(dirname "$0")"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

for asset in GeistMonoHighlight.woff2 OFL.txt LICENSE-gpu-lexer.txt; do
    curl -fsSL "https://geist-mono-highlight.vercel.app/$asset" -o "$tmp/$asset"
done
(
    cd "$tmp"
    shasum -a 256 -c <<'SUMS'
2fcf2ab476212331a9695e88a32bf18e4c73184e68dd4d70835510b15a797cb4  GeistMonoHighlight.woff2
930853ee1daa68554d9e35c8a9175affb74f699fad9a5da6ee5ebe76379d9137  OFL.txt
caae30cf8a9f7cd5771af8c15e25e877c0fd5fa14a081099786fff1574777e42  LICENSE-gpu-lexer.txt
SUMS
)
mkdir -p font
mv "$tmp"/* font/

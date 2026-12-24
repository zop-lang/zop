#!/usr/bin/env bash
# Copyright (c) 2026 Windsor Nguyen.
# SPDX-License-Identifier: Apache-2.0

# Last Rust seed, independent JIT and integration corpus. Use the exact git
# object so neither a moving branch nor a local edit can change the oracle.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
pin=$(cat "$root/tools/seed-commit")
if [[ $# != 1 ]]; then
    echo "usage: tools/reference.sh new-directory" >&2
    exit 2
fi
git -C "$root" cat-file -e "$pin^{commit}" || {
    echo "missing Zop seed. Run git fetch --no-tags origin $pin" >&2
    exit 1
}
mkdir "$1"
git -C "$root" archive "$pin" | tar -xf - -C "$1"

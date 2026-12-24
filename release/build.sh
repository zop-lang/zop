#!/bin/sh
# Copyright (c) 2026 Windsor Nguyen.
# SPDX-License-Identifier: Apache-2.0
set -eu
cd "$(dirname "$0")"
# dist copies the named executables from the package directory. Keep their
# runtime and library adjacent in the archive, just like a bootstrap build.
../.zop/zop bootstrap ../bootstrap -o .

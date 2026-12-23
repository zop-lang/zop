// Copyright (c) 2024-2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

// Compile as both C and C++ so each frontend calls Zop through the native ABI.
#include <inttypes.h>
#include <stdio.h>

#ifdef __cplusplus
extern "C" {
#endif
#define CASE(name, expr) int64_t name(int64_t, int64_t);
#include "cases.inc"
#undef CASE
#ifdef __cplusplus
}
#endif

static int check(const char *name, int64_t x, int64_t y, int64_t reference, int64_t actual) {
    int64_t expected;
    if (fread(&expected, sizeof expected, 1, stdin) != 1) {
        fprintf(stderr, "missing Rust answer for %s\n", name);
        return 1;
    }
    if (actual != expected || reference != expected) {
        fprintf(stderr, "%s at x=%" PRId64 ", y=%" PRId64 ": Rust=%" PRId64
                        ", caller=%" PRId64 ", Zop=%" PRId64 "\n",
                name, x, y, expected, reference, actual);
        return 1;
    }
    return 0;
}

int main(void) {
    int64_t x, y;
    for (size_t i = 0; i < ROW_COUNT; i++) {
        if (fread(&x, sizeof x, 1, stdin) != 1) return 1;
        if (fread(&y, sizeof y, 1, stdin) != 1) return 1;
#define CASE(name, expr) if (check(#name " " #expr, x, y, (expr), name(x, y))) return 1;
#include "cases.inc"
#undef CASE
    }
    return fgetc(stdin) != EOF || ferror(stdin);
}

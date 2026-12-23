// Copyright (c) 2024-2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

// Process-lifetime storage and byte I/O for single-file bootstrap programs.
// No part of this header reads Zop syntax or generates target code.

#include <inttypes.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef int64_t z_i64;
// Bootstrap calls pass one machine word per value, including string handles.
_Static_assert(sizeof(void *) == 8, "Zop requires a 64-bit host");
typedef int64_t z_bool;
typedef const struct text { const char *data; size_t len; } *z_str;
typedef z_i64 *z_Cell;
#define Z_LIT(s) z_literal(s)

static _Noreturn void die(const char *message) {
    fprintf(stderr, "zop: %s\n", message);
    exit(2);
}

_Noreturn void z_error(z_str message, z_i64 offset) {
    fprintf(stderr, "zop: %.*s at byte %" PRId64 "\n", (int)message->len, message->data, offset);
    exit(1);
}

_Noreturn void z_arithmetic_trap(z_i64 offset, z_bool zero) {
    fprintf(stderr, "zop: %s at byte %" PRId64 "\n",
            zero ? "DivideByZero" : "IntegerOverflow", offset);
    exit(101);
}

// Borrowed slices and map keys stay valid until the process exits.
static void *allocate(size_t size) {
    static unsigned char *next;
    static size_t left;
    const size_t align = _Alignof(max_align_t);
    if (size > SIZE_MAX - align) die("allocation too large");
    size = (size + align - 1) / align * align;
    if (size > left) {
        left = size < 65536 ? 65536 : size;
        next = calloc(1, left);
        if (!next) die("out of memory");
    }
    void *p = next;
    next += size;
    left -= size;
    return p;
}

// Opaque, fixed-size products. Constructors initialize in declaration order.
// Only generated code sees these operations, never the source namespace.
typedef struct { size_t count, initialized; z_i64 words[]; } record;

record *zop_record(z_i64 count) {
    if (count <= 0 || (size_t)count > (SIZE_MAX - sizeof(record)) / sizeof(z_i64))
        die("invalid record size");
    record *r = allocate(sizeof(record) + (size_t)count * sizeof(z_i64));
    r->count = count;
    return r;
}

void zop_init(record *r, z_i64 i, z_i64 value) {
    if ((size_t)i != r->initialized || (size_t)i >= r->count) die("invalid initialization");
    r->words[r->initialized++] = value;
}

z_i64 zop_field(record *r, z_i64 i) {
    if (r->initialized != r->count || (size_t)i >= r->count) die("invalid field");
    return r->words[i];
}

static z_str text(const char *data, size_t len) {
    struct text *s = allocate(sizeof(*s));
    *s = (struct text){data, len};
    return s;
}

z_str z_literal(const char *data) { return text(data, strlen(data)); }

z_Cell z_cell(z_i64 initial) {
    z_Cell slot = allocate(sizeof(*slot));
    *slot = initial;
    return slot;
}

z_i64 z_get(z_Cell slot) { return *slot; }
void z_set(z_Cell slot, z_i64 value) { *slot = value; }

z_bool z_same(z_str a, z_str b) {
    return a->len == b->len && memcmp(a->data, b->data, a->len) == 0;
}

z_i64 z_size(z_str s) { return (z_i64)s->len; }

z_i64 z_byte(z_str s, z_i64 pos) {
    if (pos < 0 || (size_t)pos >= s->len) die("byte index out of range");
    return (unsigned char)s->data[pos];
}

z_str z_slice(z_str s, z_i64 start, z_i64 end) {
    if (start < 0 || end < start || (size_t)end > s->len) die("slice out of range");
    return text(s->data + start, (size_t)(end - start));
}

z_str z_join(z_str a, z_str b) {
    if (!a->len) return b;
    if (!b->len) return a;
    if (b->len > INT64_MAX - a->len) die("string too large");
    char *buf = allocate(a->len + b->len);
    memcpy(buf, a->data, a->len);
    memcpy(buf + a->len, b->data, b->len);
    return text(buf, a->len + b->len);
}

z_str z_number(z_i64 value) {
    char *buf = allocate(32);
    int n = snprintf(buf, 32, "%" PRId64, value);
    if (n < 0 || n >= 32) die("number conversion failed");
    return text(buf, (size_t)n);
}

typedef struct entry {
    z_str key, value;
    struct entry *next;
} entry;
typedef struct map {
    struct map *parent;
    entry *head;
} *z_Map;

z_Map z_table(void) { return allocate(sizeof(struct map)); }

z_Map z_scope(z_Map parent) {
    z_Map map = z_table();
    map->parent = parent;
    return map;
}

void z_put(z_Map map, z_str key, z_str value) {
    entry *item = allocate(sizeof(*item));
    *item = (entry){key, value, map->head};
    map->head = item;
}

z_str z_lookup(z_Map map, z_str key) {
    for (; map; map = map->parent)
        for (entry *it = map->head; it; it = it->next)
            if (z_same(it->key, key)) return it->value;
    return Z_LIT("");
}

static z_str read_bytes(FILE *stream) {
    size_t capacity = 4096, len = 0;
    char *data = allocate(capacity);
    for (;;) {
        len += fread(data + len, 1, capacity - len, stream);
        if (ferror(stream)) die("read failed");
        if (feof(stream)) return text(data, len);
        if (capacity > INT64_MAX / 2) die("input too large");
        capacity *= 2;
        char *larger = allocate(capacity);
        memcpy(larger, data, len);
        data = larger;
    }
}

z_str z_input(void) { return read_bytes(stdin); }

z_str zop_read_file(z_i64 io, z_str path) {
    if (io != 0) die("invalid Io capability");
    if (memchr(path->data, 0, path->len)) die("invalid file path");
    char *name = allocate(path->len + 1);
    memcpy(name, path->data, path->len);
    name[path->len] = 0;
    FILE *file = fopen(name, "rb");
    if (!file) {
        fprintf(stderr, "zop: cannot open %s\n", name);
        exit(2);
    }
    z_str result = read_bytes(file);
    if (fclose(file)) die("cannot close file");
    return result;
}

// Publish only on success. A failed translation must leave no partial artifact.
static char *output;
static size_t used, capacity;

void z_write(z_str text) {
    if (!text->len) return;
    if (text->len > SIZE_MAX - used) die("output too large");
    if (used + text->len > capacity) {
        if (used + text->len > SIZE_MAX / 2) die("output too large");
        capacity = 2 * (used + text->len);
        output = realloc(output, capacity);
        if (!output) die("out of memory");
    }
    memcpy(output + used, text->data, text->len);
    used += text->len;
}

z_i64 z_main(void);

static z_str option;
z_str z_option(void) { return option; }

int main(int argc, char **argv) {
    option = z_literal(argc > 1 ? argv[1] : "");
    z_i64 code = z_main();
    if (code < 0 || code > 255) die("exit status out of range");
    if (used && (fwrite(output, 1, used, stdout) != used || fflush(stdout))) die("stdout write failed");
    return (int)code;
}

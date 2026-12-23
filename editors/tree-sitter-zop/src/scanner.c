// Copyright (c) 2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

#include "tree_sitter/parser.h"
#include "tree_sitter/alloc.h"
#include <string.h>

enum Token { NEWLINE, INDENT, DEDENT, ERROR_RECOVERY };

// Every accepted stack must fit in an incremental parse checkpoint.
typedef struct {
    uint32_t widths[TREE_SITTER_SERIALIZATION_BUFFER_SIZE / sizeof(uint32_t)];
    unsigned depth;
} Layout;

void *tree_sitter_zop_external_scanner_create(void) {
    return ts_calloc(1, sizeof(Layout));
}

void tree_sitter_zop_external_scanner_destroy(void *payload) {
    ts_free(payload);
}

unsigned tree_sitter_zop_external_scanner_serialize(void *payload, char *buffer) {
    const Layout *layout = payload;
    unsigned length = layout->depth * sizeof(uint32_t);
    memcpy(buffer, layout->widths, length);
    return length;
}

void tree_sitter_zop_external_scanner_deserialize(void *payload, const char *buffer, unsigned length) {
    Layout *layout = payload;
    layout->depth = length / sizeof(uint32_t);
    if (length) memcpy(layout->widths, buffer, length);
}

bool tree_sitter_zop_external_scanner_scan(void *payload, TSLexer *lexer, const bool *valid) {
    if (valid[ERROR_RECOVERY]) return false;

    Layout *layout = payload;
    uint32_t current = layout->depth ? layout->widths[layout->depth - 1] : 0;
    uint32_t width = 0;
    bool newline = false;

    // Leave whitespace and comments for the grammar. Multiple dedents can
    // share the same boundary, and comments retain their original spans.
    lexer->mark_end(lexer);
    for (;;) {
        if (lexer->eof(lexer)) {
            width = 0;
            break;
        }
        if (lexer->lookahead == '\n' || lexer->lookahead == '\r') {
            newline = true;
            width = 0;
        } else if (lexer->lookahead == ' ') {
            width++;
        } else if (newline && lexer->lookahead == '#') {
            while (!lexer->eof(lexer) && lexer->lookahead != '\n' && lexer->lookahead != '\r')
                lexer->advance(lexer, true);
            continue;
        } else {
            if (!newline) return false;
            break;
        }
        lexer->advance(lexer, true);
    }

    if (valid[NEWLINE]) {
        lexer->result_symbol = NEWLINE;
    } else if (valid[INDENT] && width > current) {
        if (layout->depth == TREE_SITTER_SERIALIZATION_BUFFER_SIZE / sizeof(uint32_t))
            return false;
        layout->widths[layout->depth++] = width;
        lexer->result_symbol = INDENT;
    } else if (valid[DEDENT] && width < current) {
        layout->depth--;
        lexer->result_symbol = DEDENT;
    } else {
        return false;
    }
    return true;
}

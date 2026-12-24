// Copyright (c) 2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import test from 'node:test';
import onig from 'vscode-oniguruma';
import tm from 'vscode-textmate';

const require = createRequire(import.meta.url);
const { contributes } = require('../package.json');
const [syntax] = contributes.grammars;
await onig.loadWASM(readFileSync(require.resolve('vscode-oniguruma/release/onig.wasm')));
const registry = new tm.Registry({
    onigLib: Promise.resolve(onig),
    loadGrammar: async () => tm.parseRawGrammar(readFileSync(syntax.path, 'utf8'), syntax.path),
});
const grammar = await registry.loadGrammar(syntax.scopeName);

function tokenize(source) {
    let state = tm.INITIAL;
    return source.trimEnd().split('\n').flatMap(line => {
        const { tokens, ruleStack } = grammar.tokenizeLine(line, state);
        state = ruleStack;
        return tokens.map(({ startIndex, endIndex, scopes }) =>
            [line.slice(startIndex, endIndex), scopes.at(-1)]);
    }).filter(([text]) => text.trim());
}

test('shipped examples keep identifier, operator and literal boundaries', () => {
    const tokens = tokenize(readFileSync('../../examples/answer.zop', 'utf8'));
    assert.deepEqual(tokens.map(([text]) => text),
        'fn add left : i64 , right : i64 -> i64 left + right fn answer -> i64 add 20 , 22'.split(' '));
    assert.deepEqual(tokens[1], ['add', 'entity.name.function.zop']);
    assert.deepEqual(tokens[2], ['left', 'variable.parameter.zop']);
    assert.deepEqual(tokens[4], ['i64', 'storage.type.zop']);
    assert.deepEqual(tokens.at(-4), ['add', 'entity.name.function.call.zop']);
    const records = new Map(tokenize(readFileSync('../../examples/records.zop', 'utf8')));
    assert.equal(records.get('Position'), 'entity.name.type.zop');
    assert.equal(records.get('FloorModulo'), 'constant.other.enum.zop');
    assert.equal(records.get('join'), 'entity.name.function.call.zop');
});

test('an unfinished string or call cannot swallow the next line', () => {
    const tokens = tokenize('write("x#y\\n\nkn mul mut x: f32 -> f32\n    x @ 1.25e-3 # note');
    assert.deepEqual(tokens.slice(2, 6), [
        ['"', 'string.quoted.double.zop'], ['x#y', 'string.quoted.double.zop'],
        ['\\n', 'constant.character.escape.zop'], ['kn', 'storage.type.function.zop'],
    ]);
    assert.deepEqual(tokens.slice(-3), [
        ['@', 'keyword.operator.zop'], ['1.25e-3', 'constant.numeric.float.zop'],
        ['# note', 'comment.line.number-sign.zop'],
    ]);
});

test('documentation tags, code fences and trailing comments stay distinct', () => {
    const tokens = tokenize([
        '## @param size - count', '## ```zop', '## add 1, 2', '## ```',
        '### heading', 'true ## @param x',
    ].join('\n'));
    assert.deepEqual(tokens.slice(1, 3), [
        ['@param', 'keyword.other.documentation.zop'], ['size', 'variable.parameter.zop'],
    ]);
    assert.equal(new Map(tokens).get('add'), 'entity.name.function.call.zop');
    assert.deepEqual(tokens.slice(-3), [
        ['### heading', 'comment.line.number-sign.zop'], ['true', 'constant.language.boolean.zop'],
        ['## @param x', 'comment.line.number-sign.zop'],
    ]);
});

test('named sibling imports use the Zop import scope', () => {
    const tokens = new Map(tokenize(readFileSync('../../examples/imports/main.zop', 'utf8')));
    assert.equal(tokens.get('from'), 'keyword.control.import.zop');
    assert.equal(tokens.get('import'), 'keyword.control.import.zop');
});

test('a signed step and a field access keep their own punctuation', () => {
    const tokens = tokenize('loop i = shape.rank - 1..-1 step -2\n    continue\n    break');
    assert.deepEqual(tokens.map(([text]) => text),
        ['loop', 'i', '=', 'shape', '.', 'rank', '-', '1', '..', '-', '1', 'step', '-', '2', 'continue', 'break']);
    const scopes = new Map(tokens);
    for (const keyword of ['loop', 'step', 'continue', 'break']) {
        assert.equal(scopes.get(keyword), 'keyword.control.zop');
    }
    assert.equal(scopes.get('..'), 'keyword.operator.zop');
    assert.equal(new Map(tokenize('step = 2')).get('step'), 'variable.other.zop');
});

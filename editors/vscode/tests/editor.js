// Copyright (c) 2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

const assert = require('node:assert/strict');
const { resolve } = require('node:path');
const vscode = require('vscode');

exports.run = async () => {
    const document = await vscode.workspace.openTextDocument(resolve(__dirname, '../../../examples/answer.zop'));
    assert.equal(document.languageId, 'zop');
    await vscode.window.showTextDocument(document);
    await vscode.extensions.getExtension('zop-lang.zop').activate();
    const definitions = await vscode.commands.executeCommand(
        'vscode.executeDefinitionProvider', document.uri, new vscode.Position(4, 5),
    );
    assert.equal(definitions.length, 1);
    assert.equal(definitions[0].uri.toString(), document.uri.toString());
    assert.deepEqual(definitions[0].range.start, new vscode.Position(0, 3));
    const symbols = await vscode.commands.executeCommand('vscode.executeDocumentSymbolProvider', document.uri);
    assert.deepEqual(symbols.map(symbol => symbol.name), ['add', 'answer']);
    const tokens = await vscode.commands.executeCommand('vscode.provideDocumentSemanticTokens', document.uri);
    assert.ok(tokens.data.length > 0);
    console.log('Zop definition, outline and semantic highlighting passed.');
};

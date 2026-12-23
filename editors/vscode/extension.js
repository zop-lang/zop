// Copyright (c) 2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

const { access, constants, stat } = require('node:fs/promises');
const { isAbsolute } = require('node:path');
const vscode = require('vscode');
const { LanguageClient } = require('vscode-languageclient/node');

let client;

exports.activate = async function (context) {
    // Only the user can select a program. Never run a path from .vscode/settings.json.
    const configured = vscode.workspace.getConfiguration('zop').inspect('server.path').globalValue;
    const command = configured || context.asAbsolutePath(
        process.platform === 'win32' ? 'dist/zop-lsp.exe' : 'dist/zop-lsp'
    );
    if (!isAbsolute(command)) {
        throw new Error('zop.server.path must be an absolute path to zop-lsp.');
    }
    try {
        if (!(await stat(command)).isFile()) {
            throw new Error('Expected a file');
        }
        await access(command, constants.X_OK);
    } catch (cause) {
        throw new Error(`Cannot run ${command}. Check zop.server.path or reinstall the Zop VSIX for this host. ${cause.message}`, { cause });
    }

    // The default executable transport is stdio. Explicit TransportKind.stdio adds a CLI flag.
    client = new LanguageClient('zop', 'Zop', { command }, {
        documentSelector: [{ language: 'zop', scheme: 'file' }, { language: 'zop', scheme: 'untitled' }],
    });
    await client.start();
};

exports.deactivate = () => client?.stop();

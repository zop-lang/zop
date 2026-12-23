// Copyright (c) 2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

import { execFileSync } from 'node:child_process';
import { accessSync, constants, copyFileSync, mkdirSync } from 'node:fs';
import { createVSIX } from '@vscode/vsce';

const binary = process.platform === 'win32' ? 'zop-lsp.exe' : 'zop-lsp';
let source = process.env.ZOP_LSP;
if (source === undefined) {
    const output = execFileSync('cargo', [
        'build', '--manifest-path', '../lsp/Cargo.toml', '--release', '--locked', '--message-format=json',
    ], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] });
    const artifacts = output.trim().split('\n').map(line => JSON.parse(line));
    source = artifacts.find(item => item.target?.name === 'zop-lsp' && item.executable).executable;
}
accessSync(source, constants.X_OK);
mkdirSync('dist', { recursive: true });
copyFileSync(source, `dist/${binary}`);
copyFileSync('../../LICENSE', 'LICENSE');
copyFileSync('../../NOTICE', 'NOTICE');
copyFileSync('../lsp/THIRD_PARTY_NOTICES.txt', 'dist/THIRD_PARTY_NOTICES.txt');

if (process.argv.includes('--package')) {
    await createVSIX({ target: `${process.platform}-${process.arch}`, packagePath: process.env.VSIX_OUT });
}

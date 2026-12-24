// Copyright (c) 2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

import { accessSync, constants, copyFileSync, mkdirSync } from 'node:fs';
import { createVSIX } from '@vscode/vsce';

const binary = process.platform === 'win32' ? 'zop-lsp.exe' : 'zop-lsp';
const source = process.env.ZOP_LSP ?? `../../.zop/${binary}`;
accessSync(source, constants.X_OK);
mkdirSync('dist', { recursive: true });
copyFileSync(source, `dist/${binary}`);
copyFileSync('../../LICENSE', 'LICENSE');
copyFileSync('../../NOTICE', 'NOTICE');

if (process.argv.includes('--package')) {
    await createVSIX({ target: `${process.platform}-${process.arch}`, packagePath: process.env.VSIX_OUT });
}

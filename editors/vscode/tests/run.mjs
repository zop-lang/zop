// Copyright (c) 2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

import { execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const executable = process.env.VSCODE_EXECUTABLE;
if (!executable) {
    throw new Error('Set VSCODE_EXECUTABLE to the VS Code desktop executable.');
}

const profile = mkdtempSync(join(tmpdir(), 'zop-editor-'));
try {
    execFileSync(executable, [
        '--disable-extensions', '--disable-updates', '--disable-telemetry', '--skip-welcome',
        '--user-data-dir', join(profile, 'user'), '--extensions-dir', join(profile, 'extensions'),
        '--extensionDevelopmentPath', resolve(process.env.VSCODE_EXTENSION ?? '.'),
        '--extensionTestsPath', resolve('tests/editor.js'),
    ], { stdio: 'inherit', timeout: 60000 });
} finally {
    rmSync(profile, { recursive: true, force: true });
}

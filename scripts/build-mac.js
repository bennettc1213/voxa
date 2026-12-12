// Stable Node-API keeps this module independent of Electron's V8 ABI.
if (process.platform !== 'darwin') process.exit(0);
const { execFileSync } = require('node:child_process');
const { include_dir } = require('node-api-headers');
const path = require('node:path');
execFileSync('xcrun', [
  'clang', '-std=c11', '-O2', '-Wall', '-Werror', '-DNAPI_VERSION=8',
  '-arch', 'arm64', '-arch', 'x86_64', '-mmacosx-version-min=11.0',
  '-bundle', '-undefined', 'dynamic_lookup', '-I', include_dir,
  '-framework', 'ApplicationServices', '-framework', 'Carbon',
  'mac/fn-input.c', '-o', 'mac/fn-input.node'
], { cwd: path.join(__dirname, '..'), stdio: 'inherit' });

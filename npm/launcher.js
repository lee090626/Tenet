#!/usr/bin/env node
// Runs the native tenet binary from the platform package npm installed.
// Both launchers (tenet-lang, and synthetix-cli, its name before 7.0) use it.
const { spawnSync } = require('node:child_process');

const platform = `${process.platform}-${process.arch}`;
const exe = process.platform === 'win32' ? 'tenet.exe' : 'tenet';
// Platform package names come from optionalDependencies (win32 is scoped).
const { name: launcher, optionalDependencies } = require('../package.json');
const name = Object.keys(optionalDependencies).find((n) => n.endsWith(`synthetix-cli-${platform}`));
let binary;
try {
  binary = require.resolve(`${name}/bin/${exe}`);
} catch {
  console.error(`${launcher}: no binary for ${platform}; supported: darwin-arm64, darwin-x64, linux-x64, win32-x64`);
  process.exit(1);
}
const result = spawnSync(binary, process.argv.slice(2), { stdio: 'inherit' });
if (result.error) {
  console.error(`${launcher}: ${result.error.message}`);
  process.exit(1);
}
process.exit(result.status ?? 1);

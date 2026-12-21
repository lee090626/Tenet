// Builds npm packages from release binaries: one per platform plus two
// launchers, tenet-lang and synthetix-cli (its name before 7.0), which run the
// same binary. Usage: node scripts/npm-packages.cjs <binaries> <out> <version>
const fs = require('node:fs');
const path = require('node:path');

const [binaries, out, version] = process.argv.slice(2);
if (!binaries || !out || !/^\d+\.\d+\.\d+/.test(version ?? '')) {
  console.error('usage: node scripts/npm-packages.cjs <binaries> <out> <version>');
  process.exit(1);
}
const platforms = {
  'darwin-arm64': ['darwin', 'arm64'],
  'darwin-x64': ['darwin', 'x64'],
  'linux-x64': ['linux', 'x64'],
  'win32-x64': ['win32', 'x64'],
};
const npm = path.join(__dirname, '..', 'npm');
const read = (name) => JSON.parse(fs.readFileSync(path.join(npm, name, 'package.json'), 'utf8'));
const launchers = ['tenet-lang', 'synthetix-cli'].map(read);
// Both launchers depend on the same platform packages, which keep their names.
const { optionalDependencies } = launchers[0];

for (const [platform, [os, cpu]] of Object.entries(platforms)) {
  const exe = os === 'win32' ? 'tenet.exe' : 'tenet';
  const source = path.join(binaries, `tenet-${platform}${os === 'win32' ? '.exe' : ''}`);
  const dir = path.join(out, `synthetix-cli-${platform}`);
  fs.mkdirSync(path.join(dir, 'bin'), { recursive: true });
  fs.copyFileSync(source, path.join(dir, 'bin', exe));
  fs.chmodSync(path.join(dir, 'bin', exe), 0o755);
  fs.writeFileSync(path.join(dir, 'package.json'), JSON.stringify({
    name: Object.keys(optionalDependencies).find((n) => n.endsWith(`synthetix-cli-${platform}`)),
    version,
    description: `Tenet CLI binary for ${platform}.`,
    license: launchers[0].license,
    repository: launchers[0].repository,
    os: [os],
    cpu: [cpu],
    files: [`bin/${exe}`],
  }, null, 2) + '\n');
}

for (const launcher of launchers) {
  const dir = path.join(out, launcher.name);
  fs.mkdirSync(path.join(dir, 'bin'), { recursive: true });
  fs.copyFileSync(path.join(npm, 'launcher.js'), path.join(dir, 'bin', 'tenet.js'));
  fs.chmodSync(path.join(dir, 'bin', 'tenet.js'), 0o755);
  launcher.version = version;
  for (const name of Object.keys(launcher.optionalDependencies)) {
    launcher.optionalDependencies[name] = version;
  }
  fs.writeFileSync(path.join(dir, 'package.json'), JSON.stringify(launcher, null, 2) + '\n');
}
console.log(`wrote npm packages ${version} to ${out}`);

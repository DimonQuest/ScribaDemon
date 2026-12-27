import { readFileSync } from 'node:fs';

const { packages } = JSON.parse(readFileSync(0, 'utf8'));
if (packages['']?.license !== 'GPL-3.0-only') {
  console.error('The application must declare GPL-3.0-only.');
  process.exitCode = 1;
}

const approved = new Set([
  'MIT', 'ISC', 'BSD-2-Clause', 'BSD-3-Clause', 'Apache-2.0', 'Apache-2.0 OR MIT'
]);
for (const [path, dependency] of Object.entries(packages)) {
  if (path && !approved.has(dependency.license)) {
    console.error('License review required for %s', JSON.stringify(path));
    process.exitCode = 1;
  }
}

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');

function check(packages) {
  return spawnSync(process.execPath, ['tools/ci/licenses.mjs'], {
    input: JSON.stringify({ packages }), encoding: 'utf8'
  });
}

test('approved dependencies and GPL application pass the npm license check', () => {
  const result = check({
    '': { license: 'GPL-3.0-only' },
    'node_modules/example': { license: 'MIT' }
  });
  assert.equal(result.status, 0, result.stderr);
});

test('unreviewed or missing licenses block builds without disclosing registry URLs', () => {
  for (const license of ['UNLICENSED', undefined]) {
    const result = check({
      '': { license: 'GPL-3.0-only' },
      'node_modules/example': { license, resolved: 'https://secret@example.org/' }
    });
    assert.equal(result.status, 1);
    assert.match(result.stderr, /node_modules\/example/);
    assert.doesNotMatch(result.stdout + result.stderr, /secret/);
  }
});

test('the repository ships the full GPL-3.0-only license', () => {
  const license = readFileSync(join(root, 'LICENSE'), 'utf8');
  assert.match(license, /GNU GENERAL PUBLIC LICENSE/);
  assert.match(license, /Version 3, 29 June 2007/);
  assert.match(license, /TERMS AND CONDITIONS/);
  assert.match(license, /END OF TERMS AND CONDITIONS/);
  assert.ok(license.length > 30000, 'LICENSE must contain the complete license text, not a stub');
  assert.equal(JSON.parse(readFileSync(join(root, 'package.json'), 'utf8')).license, 'GPL-3.0-only');
  assert.match(
    readFileSync(join(root, 'src-tauri', 'Cargo.toml'), 'utf8'),
    /^license = "GPL-3\.0-only"$/m
  );
  assert.match(
    readFileSync(join(root, 'src-tauri', 'speech', 'Cargo.toml'), 'utf8'),
    /^license = "GPL-3\.0-only"$/m
  );
});

test('the public project files exist', () => {
  for (const file of [
    'README.md', 'README.ru.md', 'CONTRIBUTING.md', 'CODE_OF_CONDUCT.md',
    'SECURITY.md', 'PRIVACY.md', 'CHANGELOG.md', 'ROADMAP.md',
    '.github/ISSUE_TEMPLATE/bug_report.md',
    '.github/ISSUE_TEMPLATE/feature_request.md',
    '.github/pull_request_template.md'
  ]) {
    assert.ok(existsSync(join(root, file)), `${file} must exist in the repository`);
  }
});

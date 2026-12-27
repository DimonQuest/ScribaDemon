import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';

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

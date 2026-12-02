// Throwaway, dependency-free probe. Run only on an isolated boat.dev sandbox.
import { mkdirSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { execFileSync, spawnSync } from 'node:child_process';
import { setTimeout as pause } from 'node:timers/promises';

const root = `${homedir()}/issue-353-fixture`;
const cli = `${homedir()}/squeal-dist/cli/squeal.mjs`;
mkdirSync(`${root}/src`, { recursive: true });
mkdirSync(`${root}/test`, { recursive: true });
const put = (path, text) => writeFileSync(`${root}/${path}`, text);
const cmd = (name, args) => {
  console.log(`$ ${name} ${args.join(' ')}`);
  const result = spawnSync(name, args, { cwd: root, encoding: 'utf8', timeout: 90000 });
  console.log(result.stdout, result.stderr, `exit=${result.status}`);
  if (result.error) console.log(String(result.error));
  return result;
};
const squeal = (...args) => cmd(process.execPath, [cli, ...args]);
console.log(`Node ${process.version}; CPU count ${execFileSync('getconf', ['_NPROCESSORS_ONLN'], { encoding: 'utf8' }).trim()}`);
console.log(execFileSync('cat', ['/proc/loadavg'], { encoding: 'utf8' }));
put('package.json', JSON.stringify({ name: 'issue-353-fixture', private: true, type: 'module' }));
put('squeal.config.json', JSON.stringify({ baseline: { onStart: 'lookup-only' }, nodeTest: [{ name: 'unit', argv: [], env: {}, include: ['test/*.test.mjs'] }], coverage: { enabled: false }, complexity: { enabled: false } }));
put('.gitignore', '.squeal/\n');
for (let i = 0; i < 16; i++) put(`src/value${i}.mjs`, 'export const value = 1;\n');
const imports = Array.from({ length: 16 }, (_, i) => `import { value as v${i} } from '../src/value${i}.mjs';`).join('\n');
put('test/reader.test.mjs', `${imports}\nimport { test } from 'node:test';\nimport assert from 'node:assert/strict';\ntest('all values are positive', () => assert.ok([${Array.from({ length: 16 }, (_, i) => `v${i}`).join(',')}].every(v => v > 0)));\n`);
put('src/bridge.mjs', "export { value } from './value0.mjs';\n");
put('test/transitive.test.mjs', "import { value } from '../src/bridge.mjs';\nimport { test } from 'node:test';\nimport assert from 'node:assert/strict';\ntest('positive', () => assert.ok(value > 0));\n");
cmd('git', ['init', '-q']);
cmd('git', ['add', '.']);
cmd('git', ['-c', 'user.name=Probe', '-c', 'user.email=probe@example.invalid', 'commit', '-qm', 'fixture']);
try {
  squeal('--version');
  squeal('start');
  squeal('checks');
  squeal('status', '--wait', '10000', 'src/value0.mjs');
  squeal('run', 'tests', 'test/reader.test.mjs', 'test/transitive.test.mjs', '--wait', '60000');
  console.log('CASE live: 16 source edits, neither test edited');
  for (let i = 0; i < 16; i++) put(`src/value${i}.mjs`, 'export const value = 2;\n');
  await pause(5000);
  squeal('status', '--wait', '20000', 'src/value0.mjs');
  squeal('stop');
  console.log('CASE offline: source edit before explicit restart');
  put('src/value0.mjs', 'export const value = -1;\n');
  squeal('start');
  squeal('status', '--wait', '10000', 'src/value0.mjs');
  squeal('run', 'tests', 'test/reader.test.mjs', 'test/transitive.test.mjs', '--wait', '60000');
} finally {
  squeal('stop');
}

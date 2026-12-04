// Throwaway issue-359 reproduction. No packages, browser, or repository tests.
import { mkdtempSync, mkdirSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir, loadavg, cpus } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';

const cli = process.argv[2];
if (!cli) throw new Error('usage: node probe.mjs <absolute-squeal-launcher>');
const load = loadavg()[0];
console.log(JSON.stringify({ date: new Date().toISOString(), node: process.version, load, cpus: cpus().length }));
if (load > cpus().length) {
  console.log('SKIPPED: one-minute load exceeds CPU count');
  process.exit(3);
}
const scratch = mkdtempSync(join(tmpdir(), 'issue-359-'));
const root = join(scratch, 'fixture');
for (const dir of [root, join(root, 'test'), join(scratch, 'config'), join(scratch, 'runtime')]) mkdirSync(dir);
const marker = join(scratch, 'service-ready');
const env = { ...process.env, XDG_CONFIG_HOME: join(scratch, 'config'), XDG_RUNTIME_DIR: join(scratch, 'runtime'), SQUEAL_ISSUE359_MARKER: marker };
const clean = (s) => String(s ?? '').replaceAll(scratch, '<scratch>').replaceAll(cli, 'squeal').replaceAll(process.env.HOME, '~');
function command(bin, args, timeout = 70000) {
  console.log(`$ ${bin === cli ? 'squeal' : bin} ${args.join(' ')}`);
  const out = spawnSync(bin, args, { cwd: root, env, encoding: 'utf8', timeout });
  console.log(clean(out.stdout));
  if (out.stderr) console.log(clean(out.stderr));
  console.log(`exit=${out.status}; signal=${out.signal ?? 'none'}${out.error ? `; error=${out.error.message}` : ''}`);
  return out.status;
}
writeFileSync(join(root, 'package.json'), '{"name":"issue-359-fixture","type":"module"}\n');
writeFileSync(join(root, 'squeal.config.json'), JSON.stringify({
  baseline: { onStart: 'lookup-only' },
  nodeTest: [{ name: 'probe', include: ['test/*.test.mjs'] }],
  checks: [{ name: 'browser', runner: 'nodeTest', tests: ['test/*.test.mjs'], at: 'manual' }],
  coverage: { enabled: false }, complexity: { enabled: false },
}));
for (const name of ['a', 'b']) writeFileSync(join(root, `test/${name}.test.mjs`), `import { test } from 'node:test';\ntest('${name} passes', () => {});\n`);
writeFileSync(join(root, 'test/c.test.mjs'), `import { existsSync } from 'node:fs';\nimport { test } from 'node:test';\nif (!existsSync(process.env.SQUEAL_ISSUE359_MARKER)) throw new Error('synthetic service unavailable');\ntest('service is ready', () => {});\n`);
try {
  command('git', ['init', '-q']);
  command('git', ['add', '.']);
  command(cli, ['--version']);
  command(cli, ['start']);
  command(cli, ['checks']);
  command(cli, ['run', 'browser', '--wait', '60000']);
  writeFileSync(marker, 'ready\n');
  console.log('$ create external service-ready marker (no fixture edit)');
  command(cli, ['retry', 'test/c.test.mjs', '--reason', 'environment']);
  command(cli, ['status', '--wait', '60000', 'test/a.test.mjs', 'test/b.test.mjs', 'test/c.test.mjs']);
  command(cli, ['status', '--wait', '60000', 'test/a.test.mjs', 'test/b.test.mjs', 'test/c.test.mjs', '--json']);
  command(cli, ['status', '--wait', '60000', 'test/c.test.mjs']);
  command(cli, ['run', 'browser', 'test/c.test.mjs', '--wait', '60000']);
  command(cli, ['status', '--wait', '60000', 'test/a.test.mjs', 'test/b.test.mjs', 'test/c.test.mjs']);
} finally {
  command(cli, ['stop'], 15000);
  rmSync(scratch, { recursive: true, force: true });
}
